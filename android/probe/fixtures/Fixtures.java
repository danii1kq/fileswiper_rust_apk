package io.github.danii1kq.fileswiper.fixtures;

import android.app.Activity;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.net.Uri;
import android.os.Bundle;
import android.provider.MediaStore;
import android.widget.Button;
import java.io.IOException;
import java.io.OutputStream;

/** Separate MediaStore owner. Creates synthetic files only after a button press. */
public final class Fixtures extends Activity {
    private static final String FOLDER = "Pictures/FileSwiperProbe/";
    private static final int[] COLORS = {0xff237254, 0xff193ab3, 0xff983c81};

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        Button button = new Button(this);
        button.setText("Disposable emulator only: create 3 PNG fixtures");
        button.setOnClickListener(v -> {
            button.setEnabled(false);
            new Thread(() -> {
                try {
                    for (int i = 0; i < COLORS.length; i++) create(i);
                    runOnUiThread(() -> button.setText("Fixtures ready. Open FileSwiperProbe."));
                } catch (IOException | RuntimeException e) {
                    runOnUiThread(() -> button.setText("Creation failed. Check emulator storage."));
                }
            }).start();
        });
        setContentView(button);
    }

    private void create(int index) throws IOException {
        ContentResolver resolver = getContentResolver();
        Uri images = MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY);
        String name = "fileswiper-probe-0" + (index + 1) + ".png";
        try (Cursor cursor = resolver.query(images, new String[]{"_id"},
                "owner_package_name=? AND relative_path=? AND _display_name=? AND is_pending=0",
                new String[]{getPackageName(), FOLDER, name}, null)) {
            if (cursor == null) throw new IOException();
            if (cursor.moveToFirst()) return;
        }
        ContentValues values = new ContentValues();
        values.put(MediaStore.MediaColumns.DISPLAY_NAME, name);
        values.put(MediaStore.MediaColumns.MIME_TYPE, "image/png");
        values.put(MediaStore.MediaColumns.RELATIVE_PATH, FOLDER);
        values.put(MediaStore.MediaColumns.IS_PENDING, 1);
        Uri item = resolver.insert(images, values);
        if (item == null) throw new IOException();
        boolean published = false;
        try {
            Bitmap bitmap = Bitmap.createBitmap(320 + 80 * index, 240, Bitmap.Config.ARGB_8888);
            bitmap.eraseColor(COLORS[index]);
            try (OutputStream out = resolver.openOutputStream(item, "w")) {
                if (out == null || !bitmap.compress(Bitmap.CompressFormat.PNG, 100, out))
                    throw new IOException();
            } finally {
                bitmap.recycle();
            }
            values.clear();
            values.put(MediaStore.MediaColumns.IS_PENDING, 0);
            if (resolver.update(item, values, null, null) != 1) throw new IOException();
            published = true;
        } finally {
            if (!published) resolver.delete(item, null, null);
        }
    }
}
