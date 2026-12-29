package io.github.danii1kq.fileswiper.probe.helper;

import android.app.PendingIntent;
import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.provider.MediaStore;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

import org.json.JSONException;
import org.json.JSONObject;

/**
 * In-process, one-use registry for MediaStore trash requests.
 *
 * <p>Rust freezes a request and passes only a token plus probe fixture ids. No arbitrary
 * URI list crosses the boundary: the coordinator builds the URIs itself after checking
 * that every id is a live probe fixture. The token can be prepared once, claimed once,
 * and completed once; a recreated activity waits for the pending system result instead
 * of launching the PendingIntent again.
 */
final class TrashCoordinator {
    private static final int MAX_BATCH = MediaFixtures.MAX_BATCH;
    private static final int MAX_ENTRIES = 16;
    private static final int MAX_USED_TOKENS = 256;
    private static final String ACTIVITY_CLASS =
            "io.github.danii1kq.fileswiper.probe.helper.TrashRequestActivity";

    private enum Phase { PREPARED, LAUNCHING, DONE }

    private static final class Entry {
        final String token;
        final long[] ids;
        final List<Uri> uris;
        Phase phase = Phase.PREPARED;
        JSONObject outcome;

        Entry(String token, long[] ids, List<Uri> uris) {
            this.token = token;
            this.ids = ids;
            this.uris = uris;
        }
    }

    private static final LinkedHashMap<String, Entry> ENTRIES = new LinkedHashMap<>();
    private static final LinkedHashSet<String> USED_TOKENS = new LinkedHashSet<>();

    private TrashCoordinator() {}

    private static void validateToken(String token) {
        if (token == null || token.length() < 8 || token.length() > 80) {
            throw new IllegalArgumentException("invalid_token");
        }
        for (int i = 0; i < token.length(); i++) {
            char c = token.charAt(i);
            boolean ok = (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z')
                    || (c >= '0' && c <= '9') || c == '_' || c == '-';
            if (!ok) {
                throw new IllegalArgumentException("invalid_token");
            }
        }
    }

    private static JSONObject outcome(String status, String detail, int resultCode) {
        JSONObject out = new JSONObject();
        try {
            out.put("status", status);
            out.put("detail", detail == null ? "" : detail);
            out.put("resultCode", resultCode);
        } catch (JSONException ignored) {
            // Every value is a primitive string or int.
        }
        return out;
    }

    private static void pruneLocked() {
        Iterator<Map.Entry<String, Entry>> it = ENTRIES.entrySet().iterator();
        while (ENTRIES.size() > MAX_ENTRIES && it.hasNext()) {
            Entry entry = it.next().getValue();
            if (entry.phase == Phase.DONE) {
                it.remove();
            }
        }
        Iterator<String> tokens = USED_TOKENS.iterator();
        while (USED_TOKENS.size() > MAX_USED_TOKENS && tokens.hasNext()) {
            String token = tokens.next();
            if (!ENTRIES.containsKey(token)) {
                tokens.remove();
            }
        }
    }

    /** Freezes one batch. Ids must name live, untrashed probe fixtures. */
    static synchronized void prepare(String token, long[] ids) {
        MediaFixtures.requireProbeApp();
        validateToken(token);
        if (USED_TOKENS.contains(token) || ENTRIES.containsKey(token)) {
            throw new IllegalArgumentException("duplicate_request");
        }
        for (Entry existing : ENTRIES.values()) {
            if (existing.phase != Phase.DONE) {
                throw new IllegalArgumentException("request_in_flight");
            }
        }
        if (ids == null || ids.length == 0) {
            throw new IllegalArgumentException("empty_batch");
        }
        if (ids.length > MAX_BATCH) {
            throw new IllegalArgumentException("batch_too_large");
        }
        Set<Long> seen = new HashSet<>();
        List<Uri> uris = new ArrayList<>(ids.length);
        for (long id : ids) {
            if (id <= 0 || !seen.add(id)) {
                throw new IllegalArgumentException("invalid_ids");
            }
            MediaFixtures.requireUntrashedFixture(id);
            uris.add(MediaFixtures.uriFor(id));
        }
        pruneLocked();
        ENTRIES.put(token, new Entry(token, ids.clone(), uris));
        USED_TOKENS.add(token);
    }

    /** Intent naming the non-exported helper activity; carries only the token. */
    static Intent newIntent(String token) {
        MediaFixtures.requireProbeApp();
        validateToken(token);
        Intent intent = new Intent();
        intent.setClassName(MediaFixtures.app(), ACTIVITY_CLASS);
        intent.putExtra(TrashRequestActivity.EXTRA_TOKEN, token);
        return intent;
    }

    /**
     * Called on the UI thread when the helper activity is freshly created. Returns the
     * PendingIntent exactly once for a PREPARED request, or null (with a typed outcome
     * recorded where a request exists) so the activity finishes without launching.
     */
    static synchronized PendingIntent claim(String token) {
        Entry entry = token == null ? null : ENTRIES.get(token);
        if (entry == null || entry.phase != Phase.PREPARED) {
            return null;
        }
        try {
            // Re-resolve the exact set immediately before the system prompt.
            for (long id : entry.ids) {
                MediaFixtures.requireUntrashedFixture(id);
            }
        } catch (RuntimeException e) {
            entry.phase = Phase.DONE;
            entry.outcome = outcome("changed", "fixture_changed_before_launch", 0);
            return null;
        }
        try {
            PendingIntent pending = MediaStore.createTrashRequest(
                    MediaFixtures.app().getContentResolver(), entry.uris, true);
            if (pending == null) {
                entry.phase = Phase.DONE;
                entry.outcome = outcome("rejected", "null_pending_intent", 0);
                return null;
            }
            entry.phase = Phase.LAUNCHING;
            return pending;
        } catch (RuntimeException e) {
            entry.phase = Phase.DONE;
            entry.outcome = outcome("rejected", ProbeBridge.safeError(e), 0);
            return null;
        }
    }

    /** True when a recreated helper activity should keep waiting for the system result. */
    static synchronized boolean isAwaiting(String token) {
        Entry entry = token == null ? null : ENTRIES.get(token);
        return entry != null && entry.phase == Phase.LAUNCHING;
    }

    static synchronized void complete(String token, int resultCode) {
        Entry entry = token == null ? null : ENTRIES.get(token);
        if (entry == null || entry.phase != Phase.LAUNCHING) {
            return;
        }
        String status;
        if (resultCode == Activity.RESULT_OK) {
            status = "approved";
        } else if (resultCode == Activity.RESULT_CANCELED) {
            status = "cancelled";
        } else {
            status = "unexpected_result";
        }
        entry.outcome = outcome(status, "", resultCode);
        entry.phase = Phase.DONE;
    }

    static synchronized void fail(String token, String reason) {
        Entry entry = token == null ? null : ENTRIES.get(token);
        if (entry == null || entry.phase == Phase.DONE) {
            return;
        }
        entry.outcome = outcome("send_failed", reason == null ? "" : reason, 0);
        entry.phase = Phase.DONE;
    }

    static synchronized void abandon(String token) {
        Entry entry = token == null ? null : ENTRIES.get(token);
        if (entry == null || entry.phase == Phase.DONE) {
            return;
        }
        entry.outcome = outcome("abandoned", "activity_finished_before_result", 0);
        entry.phase = Phase.DONE;
    }

    static synchronized String takeOutcome(String token) {
        Entry entry = token == null ? null : ENTRIES.remove(token);
        if (entry == null) {
            return outcome("missing", "no_in_process_request", 0).toString();
        }
        if (entry.outcome == null) {
            entry.outcome = outcome("unresolved", "no_outcome_recorded", 0);
        }
        return entry.outcome.toString();
    }
}
