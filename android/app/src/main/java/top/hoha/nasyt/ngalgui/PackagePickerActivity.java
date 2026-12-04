package top.hoha.nasyt.ngalgui;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.util.Log;
import android.view.Gravity;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.Toast;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Locale;

public final class PackagePickerActivity extends Activity {
    private static final int PICK_PACKAGE = 1;
    private Button openButton;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        openButton = new Button(this);
        openButton.setText(R.string.open_package);
        openButton.setOnClickListener(view -> openPicker());

        FrameLayout layout = new FrameLayout(this);
        layout.addView(openButton, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT,
                FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.CENTER));
        setContentView(layout);
    }

    private void openPicker() {
        Intent picker = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        picker.addCategory(Intent.CATEGORY_OPENABLE);
        // Document providers can report different MIME types for .ngal files.
        picker.setType("*/*");
        try {
            startActivityForResult(picker, PICK_PACKAGE);
        } catch (ActivityNotFoundException error) {
            showError(R.string.picker_unavailable);
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode != PICK_PACKAGE || resultCode != RESULT_OK || data == null) {
            return;
        }
        Uri uri = data.getData();
        if (uri == null) {
            showError(R.string.invalid_package);
            return;
        }

        openButton.setEnabled(false);
        openButton.setText(R.string.importing_package);
        new Thread(() -> importAndLaunch(uri), "ngal-package-import").start();
    }

    private void importAndLaunch(Uri uri) {
        try {
            String name = displayName(uri);
            if (name == null || !name.toLowerCase(Locale.ROOT).endsWith(".ngal")) {
                runOnUiThread(() -> showError(R.string.invalid_package));
                return;
            }
            File packageFile = importPackage(uri);
            runOnUiThread(() -> {
                if (isFinishing() || isDestroyed()) {
                    return;
                }
                Intent game = new Intent(this, GameActivity.class);
                game.putExtra(GameActivity.EXTRA_PACKAGE, packageFile.getAbsolutePath());
                startActivity(game);
                finish();
            });
        } catch (IOException | NoSuchAlgorithmException | SecurityException error) {
            Log.e("PackagePickerActivity", "Import failed", error);
            runOnUiThread(() -> showError(R.string.package_import_failed));
        }
    }

    private String displayName(Uri uri) {
        String[] projection = {OpenableColumns.DISPLAY_NAME};
        try (Cursor cursor = getContentResolver().query(uri, projection, null, null, null)) {
            if (cursor != null && cursor.moveToFirst()) {
                int column = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (column >= 0) {
                    return cursor.getString(column);
                }
            }
        }
        return uri.getLastPathSegment();
    }

    private File importPackage(Uri uri) throws IOException, NoSuchAlgorithmException {
        Path files = getFilesDir().toPath();
        Path games = Files.createDirectories(files.resolve("games"));
        MessageDigest sha256 = MessageDigest.getInstance("SHA-256");
        Path stagedPackage = Files.createTempFile(games, "import-", ".tmp");
        try {
            try (InputStream input = getContentResolver().openInputStream(uri);
                    FileOutputStream output = new FileOutputStream(stagedPackage.toFile())) {
                if (input == null) {
                    throw new IOException("Document provider returned no input stream");
                }
                byte[] buffer = new byte[64 * 1024];
                int count;
                while ((count = input.read(buffer)) != -1) {
                    output.write(buffer, 0, count);
                    sha256.update(buffer, 0, count);
                }
                output.getFD().sync();
            }
            Path gameDirectory = Files.createDirectories(games.resolve(toHex(sha256.digest())));
            Path packagePath = gameDirectory.resolve("game.ngal").toAbsolutePath();
            Files.move(stagedPackage, packagePath, StandardCopyOption.ATOMIC_MOVE,
                    StandardCopyOption.REPLACE_EXISTING);
            writeSelection(files, packagePath);
            return packagePath.toFile();
        } finally {
            Files.deleteIfExists(stagedPackage);
        }
    }

    private static String toHex(byte[] digest) {
        StringBuilder hex = new StringBuilder(digest.length * 2);
        for (byte value : digest) {
            hex.append(Character.forDigit((value & 0xff) >>> 4, 16));
            hex.append(Character.forDigit(value & 0x0f, 16));
        }
        return hex.toString();
    }

    private static void writeSelection(Path files, Path packagePath) throws IOException {
        Path stagedSelection = Files.createTempFile(files, "selection-", ".tmp");
        try {
            try (FileOutputStream output = new FileOutputStream(stagedSelection.toFile())) {
                output.write(packagePath.toString().getBytes(StandardCharsets.UTF_8));
                output.getFD().sync();
            }
            Files.move(stagedSelection, files.resolve("selected-package.txt"),
                    StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
        } finally {
            Files.deleteIfExists(stagedSelection);
        }
    }

    private void showError(int message) {
        openButton.setText(R.string.open_package);
        openButton.setEnabled(true);
        Toast.makeText(this, message, Toast.LENGTH_LONG).show();
    }
}
