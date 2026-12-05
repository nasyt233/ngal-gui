package top.nasyt.ngal;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.provider.Settings;
import android.widget.Toast;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;

/**
 * Tyranor-Next 第三方运行时模块入口。
 *
 * Tyranor-Next 用显式 Intent 把游戏目录传进来，这里做两件事：检查权限，然后把目录
 * 写进 selected-directory.txt 并交给 GameActivity 运行，存档仍然写在游戏目录的 save/ 下。
 */
public final class RuntimeModuleActivity extends Activity {
    private static final String ACTION_LAUNCH = "com.tyranor.runtime.action.LAUNCH";
    private static final String EXTRA_FOLDER = "com.tyranor.runtime.extra.FOLDER_PATH";
    private static final int REQUEST_STORAGE = 11;

    private String pendingFolder;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        Intent intent = getIntent();
        String folder = intent == null ? null : intent.getStringExtra(EXTRA_FOLDER);
        if (folder == null || folder.trim().isEmpty()) {
            Toast.makeText(this, "没有收到游戏目录", Toast.LENGTH_LONG).show();
            finish();
            return;
        }
        pendingFolder = folder.trim();
        File directory = new File(pendingFolder);
        if (!new File(directory, "assets/game.json").isFile()) {
            Toast.makeText(this, "不是 ngal 游戏目录：缺少 assets/game.json", Toast.LENGTH_LONG).show();
            finish();
            return;
        }
        if (Build.VERSION.SDK_INT >= 30) {
            if (!Environment.isExternalStorageManager()) {
                askAllFilesAccess();
                return;
            }
            launch(directory);
            return;
        }
        if (checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE)
                != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{
                    Manifest.permission.READ_EXTERNAL_STORAGE,
                    Manifest.permission.WRITE_EXTERNAL_STORAGE}, REQUEST_STORAGE);
            return;
        }
        launch(directory);
    }

    private void askAllFilesAccess() {
        new AlertDialog.Builder(this)
                .setTitle("需要文件访问权限")
                .setMessage("ngal-gui 需要“所有文件访问”权限，才能读取 Tyranor-Next 传来的游戏目录并把存档写回该目录。\n\n授权后请从 Tyranor-Next 重新打开游戏。")
                .setNegativeButton("取消", (dialog, which) -> finish())
                .setPositiveButton("去授权", (dialog, which) -> {
                    try {
                        startActivity(new Intent(
                                Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                                Uri.parse("package:" + getPackageName())));
                    } catch (Exception error) {
                        Toast.makeText(this, "请在系统设置里授予文件和媒体权限", Toast.LENGTH_LONG).show();
                    }
                    finish();
                })
                .setCancelable(false)
                .show();
    }

    @Override public void onRequestPermissionsResult(int requestCode, String[] permissions,
                                                    int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        if (requestCode != REQUEST_STORAGE) return;
        if (grantResults.length > 0 && grantResults[0] == PackageManager.PERMISSION_GRANTED
                && pendingFolder != null) {
            launch(new File(pendingFolder));
        } else {
            Toast.makeText(this, "没有存储权限，无法运行游戏", Toast.LENGTH_LONG).show();
            finish();
        }
    }

    private void launch(File directory) {
        try {
            Path request = getFilesDir().toPath().resolve("selected-directory.txt");
            Files.write(request, directory.getAbsolutePath().getBytes(StandardCharsets.UTF_8));
            new File(getFilesDir(), "pending-uri.txt").delete();
            new File(getFilesDir(), "selected-package.txt").delete();
            new File(getFilesDir(), "edit-request.txt").delete();
            new File(getFilesDir(), "startup-error.txt").delete();
            Intent intent = new Intent(this, GameActivity.class);
            intent.putExtra(GameActivity.EXTRA_PACKAGE, directory.getAbsolutePath());
            startActivity(intent);
        } catch (Exception error) {
            Toast.makeText(this, "启动失败：" + error.getMessage(), Toast.LENGTH_LONG).show();
        }
        finish();
    }
}
