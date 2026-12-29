package io.github.danii1kq.fileswiper.probe.helper;

import android.content.Context;
import android.content.Intent;
import android.os.Build;

import java.io.IOException;

import org.json.JSONException;
import org.json.JSONObject;

/**
 * JNI entry points of the debug probe helper AAR. Rust holds a GlobalRef to this class
 * (resolved by ProbeInitProvider.nativeInit on the main thread through the app class
 * loader) and calls these static methods. Every result is JSON; exceptions are mapped
 * to short codes so no URI, filename or raw exception text is logged or returned.
 */
public final class ProbeBridge {
    private static final String PREFS = "fileswiper_probe_journal";
    private static final String KEY = "record";

    private ProbeBridge() {}

    static String safeError(Throwable error) {
        if (error instanceof SecurityException) {
            return "security";
        }
        if (error instanceof IOException) {
            String message = error.getMessage();
            if (message != null && message.matches("[a-z_]{1,40}")) {
                return message;
            }
            return "io_error";
        }
        if (error instanceof IllegalArgumentException || error instanceof IllegalStateException) {
            String message = error.getMessage();
            if (message != null && message.matches("[a-z_]{1,40}")) {
                return message;
            }
            return error instanceof IllegalArgumentException ? "invalid_argument" : "state";
        }
        return "java_error";
    }

    private static String error(Throwable error) {
        try {
            JSONObject out = new JSONObject();
            out.put("ok", false);
            out.put("error", safeError(error));
            return out.toString();
        } catch (JSONException ignored) {
            return "{\"ok\":false,\"error\":\"java_error\"}";
        }
    }

    public static String runtimeInfo() {
        try {
            Context context = ProbeInitProvider.app();
            JSONObject out = new JSONObject();
            out.put("ok", true);
            out.put("sdk", Build.VERSION.SDK_INT);
            out.put("package", context.getPackageName());
            out.put("probePackage", MediaFixtures.PROBE_PACKAGE);
            out.put("packageMatchesProbe",
                    MediaFixtures.PROBE_PACKAGE.equals(context.getPackageName()));
            out.put("supported", MediaFixtures.PROBE_PACKAGE.equals(context.getPackageName())
                    && Build.VERSION.SDK_INT >= MediaFixtures.REQUIRED_SDK);
            out.put("fixtureDir", MediaFixtures.FIXTURE_DIR);
            out.put("fixturePrefix", MediaFixtures.FIXTURE_PREFIX);
            out.put("maxBatch", MediaFixtures.MAX_BATCH);
            out.put("thumbBoundPx", MediaFixtures.THUMB_MAX_PX);
            out.put("thumbMaxBytes", MediaFixtures.MAX_THUMB_BYTES);
            out.put("device", Build.MANUFACTURER + " " + Build.MODEL);
            out.put("release", Build.VERSION.RELEASE);
            return out.toString();
        } catch (Throwable error) {
            return error(error);
        }
    }

    public static String listFixtures() {
        try {
            JSONObject out = new JSONObject();
            out.put("ok", true);
            out.put("items", MediaFixtures.listFixtureItems());
            return out.toString();
        } catch (Throwable error) {
            return error(error);
        }
    }

    public static String getMediaItem(long id) {
        try {
            return MediaFixtures.getMediaItem(id).toString();
        } catch (Throwable error) {
            return error(error);
        }
    }

    public static String thumbnailForMedia(long id, int maxPx) {
        try {
            return MediaFixtures.thumbnailForMedia(id, maxPx).toString();
        } catch (Throwable error) {
            return error(error);
        }
    }

    public static String prepareTrash(String token, long[] ids) {
        try {
            TrashCoordinator.prepare(token, ids);
            return "{\"ok\":true}";
        } catch (Throwable error) {
            return error(error);
        }
    }

    public static Intent newTrashIntent(String token) {
        try {
            return TrashCoordinator.newIntent(token);
        } catch (Throwable error) {
            return null;
        }
    }

    public static String takeTrashOutcome(String token) {
        try {
            return TrashCoordinator.takeOutcome(token);
        } catch (Throwable error) {
            return error(error);
        }
    }

    public static void abandonTrash(String token) {
        try {
            TrashCoordinator.abandon(token);
        } catch (Throwable ignored) {
            // Best effort; the journal still reconciles from observable state.
        }
    }

    public static String readJournal() {
        try {
            return ProbeInitProvider.app()
                    .getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                    .getString(KEY, "");
        } catch (Throwable error) {
            return "";
        }
    }

    public static boolean writeJournal(String json) {
        try {
            return ProbeInitProvider.app()
                    .getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                    .edit()
                    .putString(KEY, json == null ? "" : json)
                    .commit();
        } catch (Throwable error) {
            return false;
        }
    }

    public static Intent newOpenDocumentIntent() {
        try {
            Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType("*/*");
            intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            return intent;
        } catch (Throwable error) {
            return null;
        }
    }

    public static String describeDocument(Intent intent) {
        try {
            return SafDocuments.describe(intent);
        } catch (Throwable error) {
            return error(error);
        }
    }

    public static String thumbnailForDocument(Intent intent, int maxPx) {
        try {
            return SafDocuments.thumbnail(intent, maxPx);
        } catch (Throwable error) {
            return error(error);
        }
    }
}
