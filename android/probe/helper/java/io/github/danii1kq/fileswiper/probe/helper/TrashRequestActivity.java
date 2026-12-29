package io.github.danii1kq.fileswiper.probe.helper;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.Intent;
import android.content.IntentSender;
import android.os.Bundle;

/**
 * Non-exported trampoline activity that starts a MediaStore trash PendingIntent through
 * its IntentSender and reports the system result back to the in-process coordinator.
 *
 * <p>The activity is launched for result by Rust through NSH's
 * {@code nsh::activity::start_for_result}. After a configuration change it restores the
 * token from saved state and only waits for the system result; it never launches the
 * PendingIntent a second time. After process death the in-process coordinator is gone,
 * so the activity finishes canceled and the journal handles reconciliation without
 * replay.
 */
public final class TrashRequestActivity extends Activity {
    static final String EXTRA_TOKEN =
            "io.github.danii1kq.fileswiper.probe.helper.TRASH_TOKEN";
    private static final String STATE_TOKEN = "probe_trash_token";
    private static final int REQUEST_TRASH = 0x5452;

    private String token;
    private boolean resultHandled;

    @Override
    protected void onCreate(Bundle savedState) {
        super.onCreate(savedState);
        Intent launch = getIntent();
        String fromIntent = launch == null ? null : launch.getStringExtra(EXTRA_TOKEN);

        if (savedState != null) {
            token = savedState.getString(STATE_TOKEN);
            if (token == null || !token.equals(fromIntent)) {
                finishCanceled();
                return;
            }
            // Recreated while the system prompt is in front: wait, never re-launch.
            if (!TrashCoordinator.isAwaiting(token)) {
                finishCanceled();
            }
            return;
        }

        token = fromIntent;
        if (token == null || token.isEmpty()) {
            finishCanceled();
            return;
        }
        PendingIntent pending = TrashCoordinator.claim(token);
        if (pending == null) {
            finishCanceled();
            return;
        }
        try {
            startIntentSenderForResult(pending.getIntentSender(), REQUEST_TRASH, null, 0, 0, 0);
        } catch (IntentSender.SendIntentException | RuntimeException e) {
            TrashCoordinator.fail(token, "launch_failed");
            finishCanceled();
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        if (requestCode != REQUEST_TRASH) {
            super.onActivityResult(requestCode, resultCode, data);
            return;
        }
        if (resultHandled) {
            return;
        }
        resultHandled = true;
        TrashCoordinator.complete(token, resultCode);
        setResult(resultCode == RESULT_OK ? RESULT_OK : RESULT_CANCELED);
        finish();
    }

    @Override
    protected void onSaveInstanceState(Bundle outState) {
        super.onSaveInstanceState(outState);
        if (token != null) {
            outState.putString(STATE_TOKEN, token);
        }
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        if (token != null && isFinishing() && !resultHandled) {
            TrashCoordinator.abandon(token);
        }
    }

    private void finishCanceled() {
        if (!isFinishing()) {
            setResult(RESULT_CANCELED);
            finish();
        }
    }
}
