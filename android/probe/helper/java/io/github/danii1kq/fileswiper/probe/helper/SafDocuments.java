package io.github.danii1kq.fileswiper.probe.helper;

import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.provider.DocumentsContract;

import org.json.JSONException;
import org.json.JSONObject;

/**
 * View-only inspection of a document picked through ACTION_OPEN_DOCUMENT.
 *
 * <p>This class deliberately has no delete, rename, write, create or persistable-grant
 * call. Removal stays disabled for every SAF document in the probe; the provider flags
 * are only reported so a read-only provider can be confirmed as such.
 */
final class SafDocuments {
    private SafDocuments() {}

    private static Uri documentUri(Intent intent) {
        if (intent == null) {
            return null;
        }
        Uri uri = intent.getData();
        if (uri == null || !"content".equals(uri.getScheme())) {
            return null;
        }
        Context context = ProbeInitProvider.app();
        if (!DocumentsContract.isDocumentUri(context, uri)) {
            return null;
        }
        return uri;
    }

    static String describe(Intent intent) throws JSONException {
        Context context = ProbeInitProvider.app();
        JSONObject out = new JSONObject();
        out.put("ok", true);
        out.put("accepted", false);
        out.put("removalEnabled", false);
        out.put("removalReason", "saf_view_only");
        out.put("persistableGrantTaken", false);
        Uri uri = documentUri(intent);
        if (uri == null) {
            out.put("decision", "unsupported_uri");
            return out.toString();
        }

        int resultFlags = intent.getFlags();
        out.put("grantRead", (resultFlags & Intent.FLAG_GRANT_READ_URI_PERMISSION) != 0);
        out.put("grantWrite", (resultFlags & Intent.FLAG_GRANT_WRITE_URI_PERMISSION) != 0);
        out.put("grantPersistableOffered",
                (resultFlags & Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION) != 0);
        String authority = uri.getAuthority();
        out.put("authority", authority == null ? "" : authority);

        String[] projection = {
            DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_MIME_TYPE,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_SIZE,
            DocumentsContract.Document.COLUMN_LAST_MODIFIED,
            DocumentsContract.Document.COLUMN_FLAGS,
        };
        Cursor cursor;
        try {
            cursor = context.getContentResolver().query(uri, projection, null, null, null);
        } catch (SecurityException e) {
            out.put("decision", "no_read_grant");
            return out.toString();
        }
        if (cursor == null) {
            out.put("decision", "unreadable");
            return out.toString();
        }
        try {
            if (!cursor.moveToFirst()) {
                out.put("decision", "unreadable");
                return out.toString();
            }
            String documentId = cursor.isNull(0) ? "" : cursor.getString(0);
            String mime = cursor.isNull(1) ? "" : cursor.getString(1);
            String name = cursor.isNull(2) ? "" : cursor.getString(2);
            long size = cursor.isNull(3) ? -1L : cursor.getLong(3);
            long lastModified = cursor.isNull(4) ? -1L : cursor.getLong(4);
            int flags = cursor.isNull(5) ? 0 : cursor.getInt(5);

            boolean supportsWrite =
                    (flags & DocumentsContract.Document.FLAG_SUPPORTS_WRITE) != 0;
            boolean supportsDelete =
                    (flags & DocumentsContract.Document.FLAG_SUPPORTS_DELETE) != 0;
            boolean virtual =
                    (flags & DocumentsContract.Document.FLAG_VIRTUAL_DOCUMENT) != 0;
            // Potentially permanent delete needs write + delete and a real (not virtual)
            // document. Even when this is true the probe keeps removal disabled.
            boolean providerWritable = supportsWrite && supportsDelete && !virtual;
            boolean readOnly = !providerWritable;

            out.put("accepted", true);
            out.put("decision", "view_only");
            out.put("hasDocumentId", !documentId.isEmpty());
            out.put("mime", mime);
            out.put("displayName", name);
            out.put("size", size);
            out.put("lastModified", lastModified);
            out.put("documentFlags", flags);
            out.put("sdk", Build.VERSION.SDK_INT);
            out.put("supportsWrite", supportsWrite);
            out.put("supportsDelete", supportsDelete);
            out.put("virtual", virtual);
            out.put("providerWritable", providerWritable);
            out.put("readOnly", readOnly);
            return out.toString();
        } finally {
            cursor.close();
        }
    }

    static String thumbnail(Intent intent, int maxPx) throws Exception {
        Uri uri = documentUri(intent);
        JSONObject out = new JSONObject();
        out.put("ok", false);
        if (uri == null) {
            out.put("error", "unsupported_uri");
            return out.toString();
        }
        try {
            return MediaFixtures.thumbnailForUri(uri, maxPx).toString();
        } catch (SecurityException e) {
            out.put("error", "security");
            return out.toString();
        } catch (java.io.FileNotFoundException e) {
            out.put("error", "no_thumbnail");
            return out.toString();
        } catch (java.io.IOException e) {
            out.put("error", "no_thumbnail");
            return out.toString();
        }
    }
}
