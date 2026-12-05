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
import java.util.Locale;

/**
 * Tyranor-Next 第三方运行时模块入口。
 *
 * Tyranor-Next 用显式 Intent 把游戏目录传进来。这里支持两种目标：
 * 1. 目录里直接有 assets/game.json：以该目录运行，存档写在同目录 save/；
 * 2. 目录里没有工程，但有一个 .ngal / .zip：把它当游戏包运行，存档写在包旁边。
 * 检查完权限后写进 selected-directory.txt / selected-package.txt，再交给 GameActivity。
 */
public final class RuntimeModuleActivity extends Activity {
    private static final String ACTION_LAUNCH = "com.tyranor.runtime.action.LAUNCH";
    private static final String EXTRA_FOLDER = "com.tyranor.runtime.extra.FOLDER_PATH";
    private static final int REQUEST_STORAGE = 11;

    private String pendingPath;
    private boolean pendingIsPackage;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        Intent intent = getIntent();
        String path = intent == null ? null : intent.getStringExtra(EXTRA_FOLDER);
        if (path == null || path.trim().isEmpty()) {
            Toast.makeText(this, "没有收到游戏目录", Toast.LENGTH_LONG).show();
            finish();
            return;
        }
        pendingPath = path.trim();
        File target = new File(pendingPath);

        if (target.isFile()) {
            if (!isPackage(target.getName())) {
                Toast.makeText(this, "不是 .ngal 或 .zip 游戏包", Toast.LENGTH_LONG).show();
                finish();
                return;
            }
            pendingIsPackage = true;
        } else if (new File(target, "assets/game.json").isFile()) {
            pendingIsPackage = false;
        } else {
            // 兼容：Tyranor 的目录里放的是打包好的 .ngal。
            File pack = singlePackage(target);
            if (pack == null) {
                Toast.makeText(this, "这个目录里没有 assets/game.json，也没有唯一的 .ngal/.zip",
                        Toast.LENGTH_LONG).show();
                finish();
                return;
            }
            pendingPath = pack.getAbsolutePath();
            pendingIsPackage = true;
        }

        if (Build.VERSION.SDK_INT >= 30) {
            if (!Environment.isExternalStorageManager()) {
                askAllFilesAccess();
                return;
            }
            launch();
            return;
        }
        if (checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE)
                != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{
                    Manifest.permission.READ_EXTERNAL_STORAGE,
                    Manifest.permission.WRITE_EXTERNAL_STORAGE}, REQUEST_STORAGE);
            return;
        }
        launch();
    }

    private static boolean isPackage(String name) {
        String lower = name.toLowerCase(Locale.ROOT);
        return lower.endsWith(".ngal") || lower.endsWith(".zip");
    }

    /** 目录里只有一个游戏包时返回它，多个就返回 null（不猜）。 */
    private static File singlePackage(File directory) {
        File[] files = directory.listFiles();
        if (files == null) return null;
        File found = null;
        for (File file : files) {
            if (!file.isFile() || !isPackage(file.getName())) continue;
            if (found != null) return null;
            found = file;
        }
        return found;
    }

    private void askAllFilesAccess() {
        new AlertDialog.Builder(this)
                .setTitle("需要文件访问权限")
                .setMessage("ngal-gui 需要“所有文件访问”权限，才能读取 Tyranor-Next 传来的游戏并写入存档。\n\n授权后请从 Tyranor-Next 重新打开游戏。")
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
        if (grantResults.length > 0 && grantResults[0] == PackageManager.PERMISSION_GRANTED) {
            launch();
        } else {
            Toast.makeText(this, "没有存储权限，无法运行游戏", Toast.LENGTH_LONG).show();
            finish();
        }
    }

    private void launch() {
        try {
            Path directoryRequest = getFilesDir().toPath().resolve("selected-directory.txt");
            Path packageRequest = getFilesDir().toPath().resolve("selected-package.txt");
            if (pendingIsPackage) {
                Files.write(packageRequest, pendingPath.getBytes(StandardCharsets.UTF_8));
                Files.deleteIfExists(directoryRequest);
            } else {
                Files.write(directoryRequest, pendingPath.getBytes(StandardCharsets.UTF_8));
                Files.deleteIfExists(packageRequest);
            }
            new File(getFilesDir(), "pending-uri.txt").delete();
            new File(getFilesDir(), "edit-request.txt").delete();
            new File(getFilesDir(), "startup-error.txt").delete();
            Intent intent = new Intent(this, GameActivity.class);
            intent.putExtra(GameActivity.EXTRA_PACKAGE, pendingPath);
            startActivity(intent);
        } catch (Exception error) {
            Toast.makeText(this, "启动失败：" + error.getMessage(), Toast.LENGTH_LONG).show();
        }
        finish();
    }
}
