package io.github.danii1kq.fileswiper.probe.helper;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;

/**
 * Debug-only startup provider of the probe helper AAR.
 *
 * <p>An NSH app has no Application class, so the AAR starts itself with a private
 * ContentProvider. On creation it loads libnsh.so, keeps the app context and calls the
 * Rust-side nativeInit so Rust gets a GlobalRef to ProbeBridge loaded through the app
 * class loader (Rust threads only see the boot class loader with FindClass).
 */
public final class ProbeInitProvider extends ContentProvider {
    static {
        System.loadLibrary("nsh");
    }

    private static volatile Context app;

    private static native void nativeInit();

    /** The probe app context; only valid after onCreate. */
    static Context app() {
        Context context = app;
        if (context == null) {
            throw new IllegalStateException("not_initialized");
        }
        return context;
    }

    @Override
    public boolean onCreate() {
        Context context = getContext();
        if (context == null) {
            return false;
        }
        Context application = context.getApplicationContext();
        app = application != null ? application : context;
        nativeInit();
        return true;
    }

    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] selectionArgs,
            String sortOrder) {
        return null;
    }

    @Override
    public String getType(Uri uri) {
        return null;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        throw new UnsupportedOperationException("probe init provider stores nothing");
    }

    @Override
    public int delete(Uri uri, String selection, String[] selectionArgs) {
        throw new UnsupportedOperationException("probe init provider stores nothing");
    }

    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] selectionArgs) {
        throw new UnsupportedOperationException("probe init provider stores nothing");
    }
}
