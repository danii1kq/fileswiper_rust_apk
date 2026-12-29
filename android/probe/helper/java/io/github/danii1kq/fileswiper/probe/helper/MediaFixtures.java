package io.github.danii1kq.fileswiper.probe.helper;

import android.content.ContentResolver;
import android.content.ContentUris;
import android.content.Context;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.MediaStore;
import android.util.Base64;
import android.util.Size;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Disposable MediaStore fixtures and bounded previews.
 *
 * <p>Only rows that the fixture app inserted into {@link #FIXTURE_DIR} with a
 * {@link #FIXTURE_PREFIX} display name are ever read, previewed or handed to the trash
 * coordinator. No method accepts a caller-supplied content URI.
 */
final class MediaFixtures {
    static final String PROBE_PACKAGE = "io.github.danii1kq.fileswiper.probe";
    static final String FIXTURE_OWNER = "io.github.danii1kq.fileswiper.fixtures";
    static final String FIXTURE_DIR = "Pictures/FileSwiperProbe/";
    static final String FIXTURE_PREFIX = "fileswiper-probe-";
    static final int REQUIRED_SDK = 30;
    static final int THUMB_MAX_PX = 256;
    static final int MAX_THUMB_BYTES = 128 * 1024;
    static final int MAX_BATCH = 100;
    private static final String[] FIXTURE_NAMES = {
        "fileswiper-probe-01.png",
        "fileswiper-probe-02.png",
        "fileswiper-probe-03.png",
    };
    private static final String[] COLUMNS = {
        MediaStore.MediaColumns._ID,
        MediaStore.MediaColumns.DISPLAY_NAME,
        MediaStore.MediaColumns.SIZE,
        MediaStore.MediaColumns.DATE_MODIFIED,
        MediaStore.MediaColumns.GENERATION_MODIFIED,
        MediaStore.MediaColumns.RELATIVE_PATH,
        MediaStore.MediaColumns.OWNER_PACKAGE_NAME,
        MediaStore.MediaColumns.MIME_TYPE,
        MediaStore.MediaColumns.IS_PENDING,
    };
    private static final String[] COLUMNS_WITH_TRASH = {
        MediaStore.MediaColumns._ID,
        MediaStore.MediaColumns.DISPLAY_NAME,
        MediaStore.MediaColumns.SIZE,
        MediaStore.MediaColumns.DATE_MODIFIED,
        MediaStore.MediaColumns.GENERATION_MODIFIED,
        MediaStore.MediaColumns.RELATIVE_PATH,
        MediaStore.MediaColumns.OWNER_PACKAGE_NAME,
        MediaStore.MediaColumns.MIME_TYPE,
        MediaStore.MediaColumns.IS_PENDING,
        MediaStore.MediaColumns.IS_TRASHED,
    };

    private MediaFixtures() {}

    static Context app() {
        return ProbeInitProvider.app();
    }

    /** Refuses to touch MediaStore unless packaged as the probe app on Android 11+. */
    static void requireProbeApp() {
        Context context = app();
        if (!PROBE_PACKAGE.equals(context.getPackageName())) {
            throw new IllegalStateException("not_probe_app");
        }
        if (Build.VERSION.SDK_INT < REQUIRED_SDK) {
            throw new IllegalStateException("unsupported_api");
        }
    }

    static boolean isFixtureName(String name) {
        for (String expected : FIXTURE_NAMES) {
            if (expected.equals(name)) return true;
        }
        return false;
    }

    static Uri collection() {
        return MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY);
    }

    static Uri uriFor(long id) {
        return ContentUris.withAppendedId(collection(), id);
    }

    private static String volumeName() {
        try {
            return MediaStore.getVolumeName(collection());
        } catch (RuntimeException e) {
            return "";
        }
    }

    private static String mediaVersion() {
        try {
            Context context = app();
            if (Build.VERSION.SDK_INT >= 30) {
                return MediaStore.getVersion(context, volumeName());
            }
            return MediaStore.getVersion(context);
        } catch (RuntimeException e) {
            return "";
        }
    }

    private static JSONObject rowJson(Cursor cursor, boolean withTrash) throws JSONException {
        JSONObject row = new JSONObject();
        long id = cursor.getLong(0);
        String name = cursor.isNull(1) ? "" : cursor.getString(1);
        long size = cursor.isNull(2) ? 0L : cursor.getLong(2);
        long modified = cursor.isNull(3) ? 0L : cursor.getLong(3);
        String generation = cursor.isNull(4) ? "" : cursor.getString(4);
        String dir = cursor.isNull(5) ? "" : cursor.getString(5);
        String owner = cursor.isNull(6) ? "" : cursor.getString(6);
        String mime = cursor.isNull(7) ? "" : cursor.getString(7);
        boolean pending = !cursor.isNull(8) && cursor.getInt(8) != 0;
        boolean trashed = withTrash && !cursor.isNull(9) && cursor.getInt(9) != 0;
        row.put("id", id);
        row.put("displayName", name);
        row.put("size", size);
        row.put("dateModified", modified);
        row.put("generationModified", generation);
        row.put("relativePath", dir);
        row.put("owner", owner);
        row.put("mime", mime);
        row.put("pending", pending);
        row.put("trashed", trashed);
        row.put("owned", FIXTURE_OWNER.equals(owner));
        row.put("fixture", FIXTURE_OWNER.equals(owner) && FIXTURE_DIR.equals(dir) && isFixtureName(name));
        row.put("volume", volumeName());
        row.put("mediaVersion", mediaVersion());
        return row;
    }

    /** Only published rows owned by the separate fixture package. */
    static JSONArray listFixtureItems() throws JSONException {
        requireProbeApp();
        Context context = app();
        ContentResolver resolver = context.getContentResolver();
        JSONArray rows = new JSONArray();
        String selection = MediaStore.MediaColumns.OWNER_PACKAGE_NAME + "=? AND "
                + MediaStore.MediaColumns.RELATIVE_PATH + "=? AND "
                + MediaStore.MediaColumns.DISPLAY_NAME + " LIKE ? AND "
                + MediaStore.MediaColumns.IS_PENDING + "=0";
        String[] args = {
            FIXTURE_OWNER,
            FIXTURE_DIR,
            FIXTURE_PREFIX + "%",
        };
        Cursor cursor = resolver.query(collection(), COLUMNS, selection, args,
                MediaStore.MediaColumns._ID + " ASC");
        if (cursor == null) {
            return rows;
        }
        try {
            while (cursor.moveToNext()) {
                long id = cursor.getLong(0);
                if (id <= 0) {
                    continue;
                }
                JSONObject row = rowJson(cursor, false);
                if (row.optBoolean("fixture", false)) {
                    rows.put(row);
                }
            }
        } finally {
            cursor.close();
        }
        return rows;
    }

    private static final String FIXTURE_SELECTION = MediaStore.MediaColumns._ID + "=? AND "
            + MediaStore.MediaColumns.OWNER_PACKAGE_NAME + "=? AND "
            + MediaStore.MediaColumns.RELATIVE_PATH + "=? AND "
            + MediaStore.MediaColumns.DISPLAY_NAME + " LIKE ? AND "
            + MediaStore.MediaColumns.IS_PENDING + "=0";

    /** Throws IllegalArgumentException("not_fixture") unless id is a live probe fixture. */
    static JSONObject requireUntrashedFixture(long id) {
        try {
            return requireUntrashedFixtureChecked(id);
        } catch (JSONException e) {
            throw new IllegalStateException("state");
        }
    }

    private static JSONObject requireUntrashedFixtureChecked(long id) throws JSONException {
        requireProbeApp();
        if (id <= 0) {
            throw new IllegalArgumentException("not_fixture");
        }
        Context context = app();
        String[] args = {
            Long.toString(id),
            FIXTURE_OWNER,
            FIXTURE_DIR,
            FIXTURE_PREFIX + "%",
        };
        Cursor cursor = context.getContentResolver().query(collection(), COLUMNS,
                FIXTURE_SELECTION, args, null);
        if (cursor == null) {
            throw new IllegalArgumentException("not_fixture");
        }
        try {
            if (!cursor.moveToFirst()) {
                throw new IllegalArgumentException("not_fixture");
            }
            JSONObject row = rowJson(cursor, false);
            if (!row.optBoolean("fixture", false)) {
                throw new IllegalArgumentException("not_fixture");
            }
            return row;
        } finally {
            cursor.close();
        }
    }

    /**
     * Re-queries one id including trashed rows. Returns {"ok":true,"found":false} when
     * the row is not visible to the probe (including rows owned by another app).
     */
    static JSONObject getMediaItem(long id) throws JSONException {
        requireProbeApp();
        JSONObject out = new JSONObject();
        out.put("ok", true);
        out.put("found", false);
        if (id <= 0) {
            return out;
        }
        Context context = app();
        Bundle query = new Bundle();
        query.putInt(MediaStore.QUERY_ARG_MATCH_TRASHED, MediaStore.MATCH_INCLUDE);
        query.putString(ContentResolver.QUERY_ARG_SQL_SELECTION, MediaStore.MediaColumns._ID + "=?");
        query.putStringArray(ContentResolver.QUERY_ARG_SQL_SELECTION_ARGS, new String[] {Long.toString(id)});
        Cursor cursor = context.getContentResolver().query(collection(), COLUMNS_WITH_TRASH, query, null);
        if (cursor == null) {
            return out;
        }
        try {
            if (!cursor.moveToFirst()) {
                return out;
            }
            JSONObject row = rowJson(cursor, true);
            if (!row.optBoolean("owned", false)) {
                out.put("foreign", true);
                return out;
            }
            // A trashed row may no longer live under FIXTURE_DIR; ownership plus the
            // frozen request id is the identity evidence for reconciliation.
            row.put("fixture", FIXTURE_DIR.equals(row.optString("relativePath", ""))
                    && isFixtureName(row.optString("displayName", "")));
            out.put("found", true);
            java.util.Iterator<String> keys = row.keys();
            while (keys.hasNext()) {
                String key = keys.next();
                out.put(key, row.get(key));
            }
            return out;
        } finally {
            cursor.close();
        }
    }

    private static int clampBound(int maxPx) {
        if (maxPx <= 0) {
            return THUMB_MAX_PX;
        }
        return Math.max(64, Math.min(maxPx, THUMB_MAX_PX));
    }

    private static JSONObject thumbnail(Uri uri, int maxPx) throws IOException, JSONException {
        int bound = clampBound(maxPx);
        Context context = app();
        ContentResolver resolver = context.getContentResolver();
        Bitmap thumb = null;
        try {
            if (Build.VERSION.SDK_INT < 29) {
                throw new IllegalStateException("unsupported_api");
            }
            thumb = resolver.loadThumbnail(uri, new Size(bound, bound), null);
            if (thumb == null) {
                throw new IOException("no_thumbnail");
            }
            int width = thumb.getWidth();
            int height = thumb.getHeight();
            if (width <= 0 || height <= 0) {
                throw new IOException("empty_thumbnail");
            }
            if (width > bound || height > bound) {
                float scale = Math.min((float) bound / width, (float) bound / height);
                int scaledWidth = Math.max(1, Math.round(width * scale));
                int scaledHeight = Math.max(1, Math.round(height * scale));
                Bitmap scaled = Bitmap.createScaledBitmap(thumb, scaledWidth, scaledHeight, true);
                if (scaled != thumb) {
                    thumb.recycle();
                    thumb = scaled;
                }
            }
            ByteArrayOutputStream encoded = new ByteArrayOutputStream();
            if (!thumb.compress(Bitmap.CompressFormat.JPEG, 72, encoded)) {
                throw new IOException("encode_failed");
            }
            byte[] bytes = encoded.toByteArray();
            if (bytes.length == 0 || bytes.length > MAX_THUMB_BYTES) {
                throw new IOException("thumbnail_too_large");
            }
            JSONObject out = new JSONObject();
            out.put("ok", true);
            out.put("dataUrl", "data:image/jpeg;base64," + Base64.encodeToString(bytes, Base64.NO_WRAP));
            out.put("width", thumb.getWidth());
            out.put("height", thumb.getHeight());
            out.put("bytes", bytes.length);
            out.put("maxPx", bound);
            return out;
        } finally {
            if (thumb != null && !thumb.isRecycled()) {
                thumb.recycle();
            }
        }
    }

    /** Bounded thumbnail of one live probe fixture; accepts only an internal id. */
    static JSONObject thumbnailForMedia(long id, int maxPx) throws IOException, JSONException {
        requireProbeApp();
        requireUntrashedFixture(id);
        return thumbnail(uriFor(id), maxPx);
    }

    /** Bounded thumbnail for a document URI taken from a SAF result Intent. */
    static JSONObject thumbnailForUri(Uri uri, int maxPx) throws IOException, JSONException {
        return thumbnail(uri, maxPx);
    }

    /** All fixture ids from a list, used by tests and summaries. */
    static List<Long> ids(JSONArray rows) throws JSONException {
        List<Long> ids = new ArrayList<>();
        if (rows != null) {
            for (int i = 0; i < rows.length(); i++) {
                ids.add(rows.getJSONObject(i).getLong("id"));
            }
        }
        return ids;
    }
}
