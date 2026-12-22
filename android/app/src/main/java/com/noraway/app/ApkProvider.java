package com.noraway.app;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;

import java.io.File;
import java.io.FileNotFoundException;

/**
 * Shares only the downloaded update APK with Android's package installer.
 * The file lives in the app cache folder (update/). Nothing else is shared.
 */
public class ApkProvider extends ContentProvider {
    public static final String AUTHORITY = "com.noraway.app.apkprovider";
    public static final String MIME_APK = "application/vnd.android.package-archive";

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public Cursor query(Uri uri, String[] projection, String selection,
                        String[] selectionArgs, String sortOrder) {
        // Some installers ask for the name and size before they open the file.
        MatrixCursor cursor = new MatrixCursor(new String[] {"_display_name", "_size"});
        String name = uri.getLastPathSegment();
        if (name != null && !name.isEmpty() && getContext() != null) {
            File file = new File(new File(getContext().getCacheDir(), "update"), name);
            if (file.exists() && file.isFile()) {
                cursor.addRow(new Object[] {name, file.length()});
            }
        }
        return cursor;
    }

    @Override
    public String getType(Uri uri) {
        return MIME_APK;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri uri, String selection, String[] selectionArgs) {
        return 0;
    }

    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] selectionArgs) {
        return 0;
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        String name = uri.getLastPathSegment();
        if (name == null || name.isEmpty() || name.contains("/") || name.contains("\\") || name.contains("..")) {
            throw new FileNotFoundException("Bad update file name");
        }
        if (getContext() == null) {
            throw new FileNotFoundException("No context");
        }
        File dir = new File(getContext().getCacheDir(), "update");
        File file = new File(dir, name);
        try {
            String dirPath = dir.getCanonicalPath() + File.separator;
            if (!file.getCanonicalPath().startsWith(dirPath)) {
                throw new FileNotFoundException("Update file is outside the update folder");
            }
        } catch (java.io.IOException e) {
            throw new FileNotFoundException("Could not check the update file path");
        }
        if (!file.exists()) {
            throw new FileNotFoundException("Update file is missing");
        }
        return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY);
    }
}
