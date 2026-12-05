package top.hoha.nasyt.ngalgui;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.SharedPreferences;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.provider.Settings;
import android.util.Log;
import android.view.Gravity;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.DigestOutputStream;
import java.security.MessageDigest;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Date;
import java.util.Comparator;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import java.util.zip.ZipInputStream;
import java.util.zip.ZipOutputStream;

public final class PackagePickerActivity extends Activity {
    private static final int PICK_PACKAGE = 1;
    private static final int PICK_FOLDER = 2;
    private static final int REQUEST_STORAGE = 3;
    private static final int READ = Intent.FLAG_GRANT_READ_URI_PERMISSION;
    private static final String FOLDER_URI = "shared_folder_uri";
    private static final String AUTO_SCAN = "auto_scan";
    private static final String CONFIG = "assets/game.json";
    private static final String DIRECTORY_FILE = "selected-directory.txt";
    private static final String GAMES_DIR = "games_dir";
    private static final String ERRORS = "errors.log";
    private static final String TAG = "PackagePickerActivity";
    private static final String SOURCE_EXTERNAL = "外部目录 · 存档写在游戏目录";
    private static final String SOURCE_SHARED = "共享目录（只读）";
    private static final String SOURCE_LOCAL = "应用私有目录";
    private final ExecutorService worker = Executors.newSingleThreadExecutor();
    private LinearLayout gameList;
    private TextView status;
    private Button importButton;
    private int scanGeneration;
    private boolean opening;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        buildLibrary();
        handleViewIntent(getIntent());
        if (state != null) return;
        if (!hasAllFilesAccess()) {
            showStoragePermissionDialog();
        } else if (preferences().getString(FOLDER_URI, null) == null) {
            promptSharedFolder();
        }
    }

    /** 首次启动先引导授予“所有文件访问”，这样才能直接运行外部 ngal 目录。 */
    private void showStoragePermissionDialog() {
        new AlertDialog.Builder(this)
                .setTitle("授予存储权限")
                .setMessage("ngal-gui 需要“所有文件访问”权限，才能直接运行 "
                        + gamesRoot().getAbsolutePath() + " 里的游戏，并把存档写回游戏目录。\n\n"
                        + "不授予也能用：游戏会先复制到应用内部，存档也在应用内。")
                .setNegativeButton("暂不", (dialog, which) -> promptSharedFolder())
                .setPositiveButton("去授权", (dialog, which) -> requestAllFilesAccess())
                .setCancelable(false)
                .show();
    }

    private void promptSharedFolder() {
        if (preferences().getString(FOLDER_URI, null) != null) return;
        new AlertDialog.Builder(this).setTitle("选择共享游戏目录")
                .setMessage("请选择共享存储中的 ngal 文件夹。如果没有，请在系统选择器中新建 ngal 文件夹；也可以跳过，直接导入游戏。")
                .setNegativeButton("暂不选择", null)
                .setPositiveButton("选择目录", (dialog, which) -> pickFolder()).show();
    }

    @Override protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        handleViewIntent(intent);
    }

    @Override protected void onResume() {
        super.onResume();
        if (preferences().getBoolean(AUTO_SCAN, true)) scanGames();
    }

    /** 从系统“打开方式”进来的 .ngal / .zip：确认后导入到游戏目录。 */
    private void handleViewIntent(Intent intent) {
        if (intent == null || !Intent.ACTION_VIEW.equals(intent.getAction())) return;
        Uri data = intent.getData();
        if (data == null) return;
        String name = displayName(data);
        if (!supportedName(name)) {
            showError("只能导入 .ngal 或 .zip 游戏包");
            return;
        }
        new AlertDialog.Builder(this)
                .setTitle("导入游戏包")
                .setMessage("把\n" + name + "\n导入到 " + gamesRoot().getAbsolutePath() + " ？")
                .setNegativeButton("取消", null)
                .setPositiveButton("导入", (dialog, which) -> importFromUri(data, name))
                .show();
    }

    private void importFromUri(Uri uri, String name) {
        if (!hasAllFilesAccess()) {
            showStoragePermissionDialog();
            return;
        }
        status.setText("正在导入 " + name + "…");
        worker.execute(() -> {
            try {
                File out = new File(gamesRoot(), name);
                File parent = out.getParentFile();
                if (parent != null) parent.mkdirs();
                try (InputStream input = open(uri); OutputStream output = new FileOutputStream(out)) {
                    byte[] buffer = new byte[64 * 1024];
                    int count;
                    while ((count = input.read(buffer)) != -1) output.write(buffer, 0, count);
                }
                runOnUiThread(() -> {
                    if (!active()) return;
                    Toast.makeText(this, "已导入 " + name, Toast.LENGTH_LONG).show();
                    scanGames();
                });
            } catch (Exception e) {
                logError("导入游戏包失败（" + name + "）", e);
                runOnUiThread(() -> openFailed("导入失败：" + describe(e)));
            }
        });
    }

    @Override protected void onDestroy() {
        worker.shutdownNow();
        super.onDestroy();
    }

    private SharedPreferences preferences() { return getPreferences(MODE_PRIVATE); }

    private void buildLibrary() {
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setBackgroundColor(Color.rgb(14, 19, 26));
        page.setOnApplyWindowInsetsListener((view, insets) -> {
            view.setPadding(dp(18) + insets.getSystemWindowInsetLeft(),
                    dp(16) + insets.getSystemWindowInsetTop(),
                    dp(18) + insets.getSystemWindowInsetRight(),
                    dp(12) + insets.getSystemWindowInsetBottom());
            return insets;
        });

        LinearLayout header = new LinearLayout(this);
        header.setGravity(Gravity.CENTER_VERTICAL);
        ImageView logo = new ImageView(this);
        logo.setImageResource(R.mipmap.ic_launcher);
        logo.setBackground(rounded(Color.rgb(24, 32, 42), 14));
        logo.setClipToOutline(true);
        header.addView(logo, new LinearLayout.LayoutParams(dp(56), dp(56)));

        LinearLayout titleGroup = new LinearLayout(this);
        titleGroup.setOrientation(LinearLayout.VERTICAL);
        titleGroup.setPadding(dp(14), 0, 0, 0);
        TextView title = label("ngal-gui", 24, Color.rgb(245, 248, 250), true);
        TextView subtitle = label("视觉小说游戏库", 13, Color.rgb(138, 154, 168), false);
        titleGroup.addView(title);
        titleGroup.addView(subtitle);
        header.addView(titleGroup, new LinearLayout.LayoutParams(0, -2, 1));
        header.addView(iconButton("⚙", this::showSettings));
        header.addView(iconButton("⟳", this::scanGames));
        page.addView(header);

        LinearLayout actions = new LinearLayout(this);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams actionLp = new LinearLayout.LayoutParams(-1, -2);
        actionLp.topMargin = dp(20);
        page.addView(actions, actionLp);
        importButton = action("＋ 打开游戏包", true, this::pickPackage);
        actions.addView(importButton, new LinearLayout.LayoutParams(0, dp(52), 1));
        Button create = action("＋ 创建游戏", false, this::createGame);
        LinearLayout.LayoutParams createLp = new LinearLayout.LayoutParams(0, dp(52), 1);
        createLp.leftMargin = dp(10);
        actions.addView(create, createLp);
        Button folder = action("选择 ngal 目录", false, this::pickFolder);
        LinearLayout.LayoutParams folderLp = new LinearLayout.LayoutParams(0, dp(52), 1);
        folderLp.leftMargin = dp(10);
        actions.addView(folder, folderLp);

        LinearLayout section = new LinearLayout(this);
        section.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams sectionLp = new LinearLayout.LayoutParams(-1, -2);
        sectionLp.topMargin = dp(26);
        page.addView(section, sectionLp);
        section.addView(label("我的游戏", 18, Color.rgb(236, 241, 245), true),
                new LinearLayout.LayoutParams(0, -2, 1));
        status = label("正在扫描…", 13, Color.rgb(138, 154, 168), false);
        section.addView(status);

        ScrollView scroll = new ScrollView(this);
        scroll.setClipToPadding(false);
        scroll.setPadding(0, dp(10), 0, 0);
        gameList = new LinearLayout(this);
        gameList.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(gameList);
        page.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));
        setContentView(page);
    }

    private GradientDrawable rounded(int color, float radiusDp) {
        GradientDrawable drawable = new GradientDrawable();
        drawable.setColor(color);
        drawable.setCornerRadius(dp((int) radiusDp));
        return drawable;
    }

    private TextView label(String value, int size, int color, boolean bold) {
        TextView view = label(value, size);
        view.setTextColor(color);
        if (bold) view.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        return view;
    }

    private Button action(String text, boolean primary, Runnable click) {
        Button view = new Button(this);
        view.setText(text);
        view.setAllCaps(false);
        view.setTextSize(15);
        view.setTextColor(primary ? Color.rgb(13, 38, 32) : Color.rgb(228, 236, 242));
        view.setBackground(rounded(primary ? Color.rgb(112, 224, 178) : Color.rgb(34, 44, 56), 13));
        view.setPadding(dp(8), 0, dp(8), 0);
        view.setOnClickListener(v -> click.run());
        return view;
    }

    private TextView iconButton(String glyph, Runnable click) {
        TextView view = new TextView(this);
        view.setText(glyph);
        view.setTextSize(18);
        view.setTextColor(Color.rgb(214, 226, 234));
        view.setGravity(Gravity.CENTER);
        view.setBackground(rounded(Color.rgb(30, 39, 50), 12));
        view.setOnClickListener(v -> click.run());
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(dp(42), dp(42));
        lp.leftMargin = dp(8);
        view.setLayoutParams(lp);
        return view;
    }

    private void showSettings() {
        LinearLayout panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setPadding(dp(20), dp(10), dp(20), dp(4));

        CheckBox autoScan = new CheckBox(this);
        autoScan.setText("启动时自动扫描游戏");
        autoScan.setTextSize(14);
        autoScan.setTextColor(Color.rgb(228, 236, 242));
        autoScan.setChecked(preferences().getBoolean(AUTO_SCAN, true));
        autoScan.setOnCheckedChangeListener((view, checked) -> {
            preferences().edit().putBoolean(AUTO_SCAN, checked).apply();
            if (checked) scanGames();
        });
        panel.addView(autoScan);

        boolean access = hasAllFilesAccess();
        TextView accessInfo = label(access
                ? "存储权限：已授予。可以直接运行游戏目录里的游戏，存档写在游戏目录。"
                : "存储权限：未授予。游戏会先复制到应用私有目录，存档也在应用内。",
                12, access ? Color.rgb(140, 205, 175) : Color.rgb(233, 173, 120), false);
        accessInfo.setPadding(0, dp(4), 0, dp(8));
        panel.addView(accessInfo);
        if (!access) panel.addView(settingButton("授予“所有文件访问”权限", this::requestAllFilesAccess));

        TextView rootInfo = label("游戏目录：" + gamesRoot().getAbsolutePath(), 12,
                Color.rgb(160, 176, 190), false);
        rootInfo.setPadding(0, dp(10), 0, dp(2));
        panel.addView(rootInfo);

        panel.addView(settingButton("重新扫描游戏", this::scanGames));
        panel.addView(settingButton("更改游戏目录路径…", this::editGamesRoot));
        panel.addView(settingButton("查看错误日志", this::showErrorLog));
        panel.addView(settingButton("清除导入的游戏副本", this::confirmClearImports));
        panel.addView(settingButton("关于 ngal-gui", this::showAbout));

        ScrollView scroll = new ScrollView(this);
        scroll.addView(panel);
        new AlertDialog.Builder(this).setTitle("设置").setView(scroll)
                .setPositiveButton("完成", null).show();
    }

    private Button settingButton(String text, Runnable click) {
        Button view = button(text, click);
        view.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, dp(46));
        lp.topMargin = dp(8);
        view.setLayoutParams(lp);
        return view;
    }

    private void editGamesRoot() {
        android.widget.EditText input = new android.widget.EditText(this);
        input.setText(gamesRoot().getAbsolutePath());
        input.setSingleLine(true);
        new AlertDialog.Builder(this).setTitle("游戏目录路径")
                .setMessage("例如 /storage/emulated/0/ngal")
                .setView(input)
                .setNegativeButton("取消", null)
                .setPositiveButton("保存", (dialog, which) -> {
                    String path = input.getText().toString().trim();
                    if (path.isEmpty()) return;
                    preferences().edit().putString(GAMES_DIR, path).apply();
                    scanGames();
                }).show();
    }

    private void showAbout() {
        new AlertDialog.Builder(this).setTitle("ngal-gui")
                .setMessage("视觉小说引擎 " + versionName() + "（Android ARM64）\n\n"
                        + "游戏目录：" + gamesRoot().getAbsolutePath() + "\n"
                        + "每个游戏文件夹里应有 assets/game.json。\n\n"
                        + "存档位置：游戏目录下的 save/ 文件夹。\n"
                        + "共享目录（系统文件选择器）只能读取，存档会落在应用私有目录。")
                .setPositiveButton("知道了", null).show();
    }

    private String versionName() {
        try {
            return getPackageManager().getPackageInfo(getPackageName(), 0).versionName;
        } catch (Exception e) {
            return "0.6.2";
        }
    }

    private void confirmClearImports() {
        new android.app.AlertDialog.Builder(this).setTitle("清除导入的游戏副本")
                .setMessage("只删除复制到应用内部的游戏副本和临时文件，外部 ngal 目录和存档不受影响。")
                .setNegativeButton("取消", null)
                .setPositiveButton("清除", (dialog, which) -> {
                    worker.execute(() -> {
                        deleteTree(new File(getFilesDir(), "games"));
                        runOnUiThread(() -> {
                            Toast.makeText(this, "已清除应用内的游戏副本", Toast.LENGTH_SHORT).show();
                            scanGames();
                        });
                    });
                }).show();
    }

    private static void deleteTree(File file) {
        File[] children = file.listFiles();
        if (children != null) for (File child : children) deleteTree(child);
        //noinspection ResultOfMethodCallIgnored
        file.delete();
    }

    private void showErrorLog() {
        String text = errorLogText();
        TextView view = new TextView(this);
        view.setText(text);
        view.setTextIsSelectable(true);
        view.setTextSize(12);
        view.setTypeface(Typeface.MONOSPACE);
        view.setTextColor(Color.rgb(226, 232, 238));
        view.setPadding(dp(16), dp(12), dp(16), dp(12));
        ScrollView scroll = new ScrollView(this);
        scroll.addView(view);
        new AlertDialog.Builder(this).setTitle("错误日志")
                .setView(scroll)
                .setPositiveButton("关闭", null)
                .setNeutralButton("复制全部", (dialog, which) -> copyText(text))
                .setNegativeButton("清空", (dialog, which) -> {
                    new File(getFilesDir(), ERRORS).delete();
                    new File(getFilesDir(), "startup-error.txt").delete();
                    new File(getFilesDir(), "launch.log").delete();
                }).show();
    }

    private void copyText(String text) {
        ClipboardManager manager = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        if (manager != null) {
            manager.setPrimaryClip(ClipData.newPlainText("ngal-gui 错误日志", text));
            Toast.makeText(this, "已复制", Toast.LENGTH_SHORT).show();
        }
    }

    private String errorLogText() {
        StringBuilder text = new StringBuilder();
        File startup = new File(getFilesDir(), "startup-error.txt");
        if (startup.isFile()) {
            try { text.append("启动错误：\n").append(new String(readSmall(startup), StandardCharsets.UTF_8)).append("\n\n"); }
            catch (IOException ignored) { /* Unreadable log. */ }
        }
        File launch = new File(getFilesDir(), "launch.log");
        if (launch.isFile()) {
            try { text.append("启动记录：\n").append(new String(readSmall(launch), StandardCharsets.UTF_8)).append("\n\n"); }
            catch (IOException ignored) { /* Unreadable log. */ }
        }
        File log = new File(getFilesDir(), ERRORS);
        if (log.isFile()) {
            try { text.append(new String(readSmall(log), StandardCharsets.UTF_8)); }
            catch (IOException ignored) { /* Unreadable log. */ }
        }
        if (text.length() == 0) return "暂无错误记录。";
        return text.toString();
    }

    private void logError(String context, Throwable error) {
        appendLog(context + (error == null ? "" : "：" + describe(error)) + "\n");
    }

    private void appendLog(String entry) {
        File file = new File(getFilesDir(), ERRORS);
        try {
            if (file.length() > 512 * 1024) {
                byte[] data = Files.readAllBytes(file.toPath());
                Files.write(file.toPath(), Arrays.copyOfRange(data, data.length / 2, data.length));
            }
            String stamp = new SimpleDateFormat("MM-dd HH:mm:ss", Locale.ROOT).format(new Date());
            try (OutputStream output = new FileOutputStream(file, true)) {
                output.write((stamp + "  " + entry).getBytes(StandardCharsets.UTF_8));
            }
        } catch (Exception ignored) { /* Logging must never break the library. */ }
    }

    private static String describe(Throwable error) {
        String message = error.getMessage();
        return error.getClass().getSimpleName() + (message == null ? "" : "：" + message);
    }

    private TextView label(String value, int size) {
        TextView view = new TextView(this);
        view.setText(value);
        view.setTextColor(Color.WHITE);
        view.setTextSize(size);
        return view;
    }

    private Button button(String text, Runnable click) {
        Button view = new Button(this);
        view.setText(text);
        view.setAllCaps(false);
        view.setTextSize(14);
        view.setTextColor(Color.rgb(228, 236, 242));
        view.setBackground(rounded(Color.rgb(34, 44, 56), 12));
        view.setPadding(dp(14), 0, dp(14), 0);
        view.setOnClickListener(v -> click.run());
        return view;
    }

    private int dp(int value) { return Math.round(value * getResources().getDisplayMetrics().density); }

    private void pickFolder() {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
        intent.addFlags(READ | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
        pick(intent, PICK_FOLDER);
    }

    private void pickPackage() {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("*/*");
        intent.addFlags(READ);
        pick(intent, PICK_PACKAGE);
    }

    private void pick(Intent intent, int request) {
        if (opening) return;
        try { startActivityForResult(intent, request); }
        catch (android.content.ActivityNotFoundException e) { showError(R.string.picker_unavailable); }
    }

    @Override protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (result != RESULT_OK || data == null || data.getData() == null) return;
        Uri uri = data.getData();
        if (request == PICK_PACKAGE) {
            openGame(new Game(null, null, null, uri, null, SOURCE_SHARED), true);
        } else if (request == PICK_FOLDER) {
            String previous = preferences().getString(FOLDER_URI, null);
            int grantFlags = data.getFlags() & READ;
            if (grantFlags == 0) {
                Toast.makeText(this, "系统没有授予目录读取权限，请重试并允许访问。", Toast.LENGTH_LONG).show();
                return;
            }
            try {
                getContentResolver().takePersistableUriPermission(uri, grantFlags);
                preferences().edit().putString(FOLDER_URI, uri.toString()).apply();
            } catch (SecurityException e) {
                Toast.makeText(this, "无法保留共享目录的访问权限，请重新选择。", Toast.LENGTH_LONG).show();
                return;
            }
            if (previous != null && !previous.equals(uri.toString())) {
                try { getContentResolver().releasePersistableUriPermission(Uri.parse(previous), READ); }
                catch (SecurityException ignored) { /* Already revoked. */ }
            }
            scanGames();
        }
    }

    private void scanGames() {
        if (gameList == null || opening) return;
        int generation = ++scanGeneration;
        status.setText("正在扫描游戏…");
        String saved = preferences().getString(FOLDER_URI, null);
        boolean direct = hasAllFilesAccess();
        boolean sameSharedRoot = saved != null && sameNgalFolder(saved);
        worker.execute(() -> {
            List<Game> games = new ArrayList<>();
            File[] directories = new File(getFilesDir(), "games").listFiles(File::isDirectory);
            if (directories != null) {
                for (File directory : directories) {
                    File pack = new File(directory, "game.ngal");
                    if (!pack.isFile()) continue;
                    String fallback = directory.getName().substring(0, Math.min(8, directory.getName().length()));
                    try { fallback = new String(readSmall(new File(directory, "title.txt")), StandardCharsets.UTF_8); }
                    catch (IOException ignored) { /* Legacy import. */ }
                    try {
                        Game game = new Game(packageTitle(pack, fallback, true), pack, null, null, null,
                                SOURCE_LOCAL);
                        game.icon = packageLogo(pack);
                        games.add(game);
                    } catch (Exception e) { Log.w(TAG, "Skipping unreadable private package", e); }
                }
            }
            List<String> warnings = new ArrayList<>();
            if (direct) {
                try { scanExternal(games); }
                catch (Exception e) {
                    Log.w(TAG, "Could not scan external ngal folder", e);
                    warnings.add("无法读取 /storage/emulated/0/ngal，请检查存储权限");
                }
            }
            if (saved != null && !(direct && sameSharedRoot)) {
                try {
                    Uri tree = Uri.parse(saved);
                    scanTree(tree, DocumentsContract.getTreeDocumentId(tree), "ngal", games, new HashSet<>(), 0);
                } catch (Exception e) {
                    Log.w(TAG, "Could not scan shared folder", e);
                    warnings.add("无法扫描共享目录，请检查权限或重新选择");
                }
            }
            games.sort(Comparator.comparing(game -> game.title.toLowerCase(Locale.ROOT)));
            String warning = warnings.isEmpty() ? "" : " · " + String.join(" · ", warnings);
            String summary = (games.isEmpty()
                    ? (direct ? "还没有游戏，把游戏文件夹放在 /storage/emulated/0/ngal 下" : "还没有游戏")
                    : games.size() + " 个游戏") + warning;
            runOnUiThread(() -> {
                if (!active() || generation != scanGeneration || opening) return;
                status.setText(summary);
                gameList.removeAllViews();
                for (Game game : games) addGame(game);
            });
        });
    }

    /** 外部游戏根目录，默认 /storage/emulated/0/ngal。 */
    private File gamesRoot() {
        String saved = preferences().getString(GAMES_DIR, null);
        if (saved != null && !saved.trim().isEmpty()) return new File(saved.trim());
        return new File(Environment.getExternalStorageDirectory(), "ngal");
    }

    /** 有“所有文件访问”权限时，直接扫描外部游戏根目录。 */
    private void scanExternal(List<Game> games) {
        File root = gamesRoot();
        File[] entries = root.listFiles();
        if (entries == null) return;
        Arrays.sort(entries, Comparator.comparing(File::getName, String.CASE_INSENSITIVE_ORDER));
        for (File entry : entries) {
            if (entry.isDirectory()) {
                if (!new File(entry, CONFIG).isFile()) continue;
                String title = entry.getName();
                String logo = null;
                try (InputStream input = Files.newInputStream(new File(entry, CONFIG).toPath())) {
                    JSONObject config = new JSONObject(new String(readSmall(input), StandardCharsets.UTF_8));
                    String configured = config.optString("title", "").trim();
                    if (!configured.isEmpty()) title = configured;
                    logo = safeLogoPath(config.optString("logo", ""));
                } catch (Exception e) { Log.w(TAG, "Unreadable project title", e); }
                Game game = new Game(title, null, entry, null, null, SOURCE_EXTERNAL);
                if (logo != null) {
                    File image = new File(entry, logo);
                    if (image.isFile()) game.icon = BitmapFactory.decodeFile(image.getAbsolutePath());
                }
                games.add(game);
            } else if (supportedName(entry.getName())) {
                try {
                    Game game = new Game(packageTitle(entry, baseName(entry.getName()), true), entry, null,
                            null, null, SOURCE_EXTERNAL);
                    game.icon = packageLogo(entry);
                    games.add(game);
                } catch (Exception e) {
                    Log.w(TAG, "Skipping unreadable external package", e);
                    logError("无法读取游戏包（" + entry.getName() + "）", e);
                }
            }
        }
    }

    private boolean hasAllFilesAccess() {
        if (Build.VERSION.SDK_INT >= 30) return Environment.isExternalStorageManager();
        return checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE)
                == PackageManager.PERMISSION_GRANTED;
    }

    private void requestAllFilesAccess() {
        if (Build.VERSION.SDK_INT >= 30) {
            try {
                startActivity(new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                        Uri.parse("package:" + getPackageName())));
                return;
            } catch (Exception ignored) {
                try {
                    startActivity(new Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION));
                    return;
                } catch (Exception e) {
                    showError("系统没有提供存储权限设置页。");
                    return;
                }
            }
        }
        requestPermissions(new String[]{Manifest.permission.WRITE_EXTERNAL_STORAGE, Manifest.permission.READ_EXTERNAL_STORAGE},
                REQUEST_STORAGE);
    }

    @Override public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(request, permissions, results);
        if (request == REQUEST_STORAGE) scanGames();
    }

    private static boolean sameNgalFolder(String treeUri) {
        try {
            String decoded = Uri.decode(treeUri);
            return decoded.endsWith(":ngal") || decoded.endsWith(":ngal/");
        } catch (Exception e) { return false; }
    }

    private void addGame(Game game) {
        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(dp(12), dp(10), dp(10), dp(10));
        row.setBackground(rounded(Color.rgb(26, 34, 44), 16));

        ImageView icon = new ImageView(this);
        if (game.icon != null) icon.setImageBitmap(game.icon);
        else icon.setImageResource(R.mipmap.ic_launcher);
        icon.setScaleType(ImageView.ScaleType.CENTER_CROP);
        icon.setBackground(rounded(Color.rgb(34, 44, 56), 12));
        icon.setClipToOutline(true);
        row.addView(icon, new LinearLayout.LayoutParams(dp(46), dp(46)));

        LinearLayout info = new LinearLayout(this);
        info.setOrientation(LinearLayout.VERTICAL);
        info.setPadding(dp(12), 0, dp(8), 0);
        info.addView(label(game.title, 16, Color.rgb(240, 245, 248), true));
        info.addView(label(game.source, 12, Color.rgb(132, 150, 164), false));
        row.addView(info, new LinearLayout.LayoutParams(0, -2, 1));

        if (game.directory != null) {
            Button edit = action("编辑", false, () -> launchEditor(game.directory));
            LinearLayout.LayoutParams editLp = new LinearLayout.LayoutParams(dp(58), dp(42));
            editLp.rightMargin = dp(6);
            row.addView(edit, editLp);
        }
        Button more = action("⋯", false, () -> showGameMenu(game));
        LinearLayout.LayoutParams moreLp = new LinearLayout.LayoutParams(dp(42), dp(42));
        moreLp.rightMargin = dp(6);
        row.addView(more, moreLp);
        Button open = action("打开", true, () -> openGame(game, false));
        row.addView(open, new LinearLayout.LayoutParams(dp(66), dp(42)));

        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, -2);
        lp.bottomMargin = dp(10);
        gameList.addView(row, lp);
    }

    private void scanTree(Uri tree, String id, String name, List<Game> games, Set<String> seen,
                          int depth) throws Exception {
        if (depth > 32 || !seen.add(id)) return;
        List<Document> documents = children(tree, id);
        for (Document document : documents) {
            if (!document.directory || !"assets".equals(document.name)) continue;
            for (Document asset : children(tree, document.id)) {
                if (asset.directory || !"game.json".equals(asset.name)) continue;
                String title = name;
                String logo = null;
                try (InputStream input = open(documentUri(tree, asset.id))) {
                    JSONObject config = new JSONObject(new String(readSmall(input), StandardCharsets.UTF_8));
                    title = config.optString("title", "").trim();
                    if (title.isEmpty()) title = name;
                    logo = safeLogoPath(config.optString("logo", ""));
                } catch (Exception e) { Log.w(TAG, "Unreadable project title", e); }
                Game game = new Game(title, null, null, tree, id, SOURCE_SHARED);
                if (logo != null) game.icon = readDocumentImage(tree, id, logo);
                games.add(game);
                return;
            }
        }
        for (Document document : documents) {
            if (document.directory) scanTree(tree, document.id, document.name, games, seen, depth + 1);
            else if (supportedName(document.name)) {
                games.add(new Game(baseName(document.name), null, null,
                        documentUri(tree, document.id), null, SOURCE_SHARED));
            }
        }
    }

    private static String safeLogoPath(String logo) {
        if (logo == null || logo.isEmpty() || logo.startsWith("/") || logo.contains("\\")
                || logo.indexOf('\0') >= 0) return null;
        for (String part : logo.split("/")) if (part.equals("..") || part.equals(".")) return null;
        return "assets/portraits/" + logo;
    }

    private Bitmap readDocumentImage(Uri tree, String projectId, String path) {
        String parent = projectId;
        String[] parts = path.split("/");
        try {
            for (int i = 0; i < parts.length; i++) {
                Document found = null;
                for (Document child : children(tree, parent)) {
                    if (parts[i].equals(child.name)) { found = child; break; }
                }
                if (found == null || found.directory != (i < parts.length - 1)) return null;
                if (i == parts.length - 1) {
                    try (InputStream input = open(documentUri(tree, found.id))) {
                        return BitmapFactory.decodeStream(input);
                    }
                }
                parent = found.id;
            }
        } catch (Exception e) { Log.w(TAG, "Could not load configured game logo", e); }
        return null;
    }

    private Bitmap packageLogo(File pack) {
        try (ZipFile zip = new ZipFile(pack)) {
            ZipEntry configEntry = zip.getEntry(CONFIG);
            if (configEntry == null) return null;
            String logo;
            try (InputStream input = zip.getInputStream(configEntry)) {
                logo = safeLogoPath(new JSONObject(new String(readSmall(input), StandardCharsets.UTF_8))
                        .optString("logo", ""));
            }
            if (logo == null) return null;
            ZipEntry image = zip.getEntry(logo);
            if (image == null || image.isDirectory() || image.getSize() > 8 * 1024 * 1024) return null;
            try (InputStream input = zip.getInputStream(image)) { return BitmapFactory.decodeStream(input); }
        } catch (Exception e) { Log.w(TAG, "Could not load configured game logo", e); return null; }
    }

    private List<Document> children(Uri tree, String parentId) throws IOException {
        checkInterrupted();
        Uri uri = DocumentsContract.buildChildDocumentsUriUsingTree(tree, parentId);
        List<Document> result = new ArrayList<>();
        try (Cursor cursor = getContentResolver().query(uri, new String[]{
                DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                DocumentsContract.Document.COLUMN_DISPLAY_NAME,
                DocumentsContract.Document.COLUMN_MIME_TYPE}, null, null, null)) {
            if (cursor == null) throw new IOException("No results from document provider");
            while (cursor.moveToNext()) {
                String id = cursor.getString(0);
                String name = cursor.getString(1);
                if (id != null && name != null) result.add(new Document(id, name,
                        DocumentsContract.Document.MIME_TYPE_DIR.equals(cursor.getString(2))));
            }
        }
        result.sort(Comparator.comparing(document -> document.name));
        return result;
    }

    private static Uri documentUri(Uri tree, String id) {
        return DocumentsContract.buildDocumentUriUsingTree(tree, id);
    }

    private InputStream open(Uri uri) throws IOException {
        InputStream input = getContentResolver().openInputStream(uri);
        if (input == null) throw new IOException("No document stream");
        return input;
    }

    private String displayName(Uri uri) {
        try (Cursor cursor = getContentResolver().query(uri, new String[]{OpenableColumns.DISPLAY_NAME},
                null, null, null)) {
            if (cursor != null && cursor.moveToFirst() && cursor.getString(0) != null) return cursor.getString(0);
        }
        return uri.getLastPathSegment();
    }

    private void openGame(Game game, boolean manual) {
        if (opening) return;
        if (game.directory != null) {
            if (!hasAllFilesAccess()) {
                Toast.makeText(this, "需要“所有文件访问”权限才能直接运行外部目录，请在设置中授予。",
                        Toast.LENGTH_LONG).show();
                return;
            }
            launchDirectory(game.directory);
            return;
        }
        if (game.pack != null) {
            launchPack(game.pack);
            return;
        }
        if (game.uri == null) {
            showError(R.string.package_import_failed);
            return;
        }
        if (game.projectId == null) {
            if (manual) {
                String name = displayName(game.uri);
                if (!supportedName(name)) {
                    showError(R.string.package_import_failed);
                    return;
                }
            }
            launchSharedUri(game.uri);
            return;
        }
        // SAF 目录没有真实路径：退回“打包到应用私有目录再运行”。
        opening = true;
        importButton.setEnabled(false);
        status.setText("正在打包共享目录中的游戏…");
        worker.execute(() -> {
            try {
                File pack = importGame(game, game.title, true);
                checkInterrupted();
                runOnUiThread(() -> {
                    if (!active()) return;
                    opening = false;
                    importButton.setEnabled(true);
                    launchPack(pack);
                });
            } catch (Exception e) {
                logError("打包共享目录游戏失败（" + game.title + "）", e);
                runOnUiThread(() -> openFailed("打包共享目录游戏失败：" + describe(e)
                        + "\n可在「设置 → 错误日志」查看详情。"));
            }
        });
    }

    /** 每个游戏的「⋯」菜单：游戏设置 / 分享。 */
    private void showGameMenu(Game game) {
        List<String> items = new ArrayList<>();
        List<Runnable> actions = new ArrayList<>();
        if (game.directory != null) {
            items.add("游戏设置");
            actions.add(() -> launchEditor(game.directory, true));
        }
        items.add("分享游戏包");
        actions.add(() -> shareGame(game));
        new AlertDialog.Builder(this)
                .setTitle(game.title)
                .setItems(items.toArray(new String[0]), (dialog, which) -> actions.get(which).run())
                .setNegativeButton("取消", null)
                .show();
    }

    /** 分享：已导入的包直接分享，外部目录先打成 zip，共享目录直接分享 URI。 */
    private void shareGame(Game game) {
        if (game.pack != null && game.pack.isFile()) {
            shareFile(game.pack);
            return;
        }
        if (game.directory != null) {
            status.setText("正在打包 " + game.title + "…");
            worker.execute(() -> {
                try {
                    File pack = packDirectory(game.directory, game.title);
                    runOnUiThread(() -> {
                        if (!active()) return;
                        status.setText("就绪");
                        shareFile(pack);
                    });
                } catch (Exception e) {
                    logError("分享前打包失败（" + game.title + "）", e);
                    runOnUiThread(() -> openFailed("打包失败：" + describe(e)));
                }
            });
            return;
        }
        if (game.uri != null) {
            Intent intent = new Intent(Intent.ACTION_SEND);
            intent.setType("application/octet-stream");
            intent.putExtra(Intent.EXTRA_STREAM, game.uri);
            intent.addFlags(READ);
            startActivity(Intent.createChooser(intent, "分享游戏包"));
            return;
        }
        showError("这个游戏没有可分享的文件");
    }

    private File shareDir() throws IOException {
        File dir = new File(getCacheDir(), "share");
        if (!dir.isDirectory() && !dir.mkdirs()) throw new IOException("无法创建分享目录");
        return dir;
    }

    private File packDirectory(File directory, String title) throws IOException {
        File assets = new File(directory, "assets");
        if (!assets.isDirectory()) throw new IOException("这个目录里没有 assets");
        String safe = title.replaceAll("[\\\\/:*?\"<>|]", "_").trim();
        if (safe.isEmpty()) safe = "game";
        File out = new File(shareDir(), safe + ".zip");
        try (ZipOutputStream zip = new ZipOutputStream(new FileOutputStream(out))) {
            addZipDirectory(zip, assets, "assets");
        }
        return out;
    }

    private void addZipDirectory(ZipOutputStream zip, File dir, String prefix) throws IOException {
        File[] files = dir.listFiles();
        if (files == null) return;
        Arrays.sort(files, Comparator.comparing(File::getName));
        for (File file : files) {
            if (file.getName().startsWith(".")) continue;
            String path = prefix + "/" + file.getName();
            if (file.isDirectory()) {
                addZipDirectory(zip, file, path);
            } else if (file.isFile()) {
                zip.putNextEntry(new ZipEntry(path));
                try (InputStream input = new java.io.FileInputStream(file)) {
                    byte[] buffer = new byte[64 * 1024];
                    int count;
                    while ((count = input.read(buffer)) != -1) zip.write(buffer, 0, count);
                }
                zip.closeEntry();
            }
        }
    }

    private void shareFile(File source) {
        try {
            File target = new File(shareDir(), source.getName());
            if (!source.getCanonicalPath().equals(target.getCanonicalPath())) {
                Files.copy(source.toPath(), target.toPath(), StandardCopyOption.REPLACE_EXISTING);
            }
            Uri uri = NgalShareProvider.uriFor(target);
            Intent intent = new Intent(Intent.ACTION_SEND);
            intent.setType("application/octet-stream");
            intent.putExtra(Intent.EXTRA_STREAM, uri);
            intent.putExtra(Intent.EXTRA_SUBJECT, source.getName());
            intent.addFlags(READ);
            startActivity(Intent.createChooser(intent, "分享游戏包"));
        } catch (Exception e) {
            logError("分享失败（" + source.getName() + "）", e);
            showError("分享失败：" + describe(e));
        }
    }

    private void createGame() {
        if (!hasAllFilesAccess()) {
            showStoragePermissionDialog();
            return;
        }
        android.widget.EditText input = new android.widget.EditText(this);
        input.setSingleLine(true);
        input.setHint("我的游戏");
        new AlertDialog.Builder(this).setTitle("创建游戏")
                .setMessage("会在 " + gamesRoot().getAbsolutePath() + " 下新建游戏文件夹，并进入编辑器。")
                .setView(input)
                .setNegativeButton("取消", null)
                .setPositiveButton("创建", (dialog, which) -> {
                    String name = input.getText().toString().trim();
                    if (name.isEmpty()) return;
                    if (name.contains("/") || name.contains("\\") || name.contains("..")) {
                        showError("名字里不能包含 / \\ 或 ..");
                        return;
                    }
                    File directory = new File(gamesRoot(), name);
                    if (!directory.isDirectory() && !directory.mkdirs()) {
                        showError("无法创建目录，请检查存储权限。");
                        return;
                    }
                    launchEditor(directory);
                }).show();
    }

    private void launchEditor(File directory) {
        launchEditor(directory, false);
    }

    /** openSettings=true 时编辑器会直接打开「游戏设置」窗口。 */
    private void launchEditor(File directory, boolean openSettings) {
        try {
            if (!directory.isDirectory() && !directory.mkdirs()) {
                throw new IOException("无法创建目录");
            }
            writeAtomically(getFilesDir().toPath().resolve("edit-request.txt"),
                    directory.getAbsolutePath() + (openSettings ? "\nsettings" : ""));
            new File(getFilesDir(), "pending-uri.txt").delete();
            new File(getFilesDir(), "selected-package.txt").delete();
            new File(getFilesDir(), DIRECTORY_FILE).delete();
            Intent intent = new Intent(this, GameActivity.class);
            intent.putExtra(GameActivity.EXTRA_PACKAGE, directory.getAbsolutePath());
            startActivity(intent);
        } catch (Exception e) {
            logError("启动编辑器失败（" + directory.getAbsolutePath() + "）", e);
            showError("启动编辑器失败：" + describe(e));
        }
    }

    /** 直接以外部目录为工作目录运行，存档写在该目录的 save/ 下。 */
    private void launchDirectory(File directory) {
        File config = new File(directory, CONFIG);
        if (!config.isFile()) {
            Toast.makeText(this, "这个文件夹里没有 assets/game.json，不是游戏目录。",
                    Toast.LENGTH_LONG).show();
            return;
        }
        if (!directory.canWrite()) {
            Toast.makeText(this, "无法写入该目录，存档会失败。请检查存储权限。",
                    Toast.LENGTH_LONG).show();
        }
        try {
            writeAtomically(getFilesDir().toPath().resolve(DIRECTORY_FILE),
                    directory.getAbsolutePath());
            new File(getFilesDir(), "pending-uri.txt").delete();
            new File(getFilesDir(), "selected-package.txt").delete();
            Intent intent = new Intent(this, GameActivity.class);
            intent.putExtra(GameActivity.EXTRA_PACKAGE, directory.getAbsolutePath());
            startActivity(intent);
        } catch (Exception e) {
            logError("启动外部目录失败（" + directory.getAbsolutePath() + "）", e);
            showError("启动失败：" + describe(e));
        }
    }

    private void launchPack(File pack) {
        try {
            writeAtomically(getFilesDir().toPath().resolve("selected-package.txt"),
                    pack.getAbsolutePath());
            new File(getFilesDir(), "pending-uri.txt").delete();
            new File(getFilesDir(), DIRECTORY_FILE).delete();
            Intent intent = new Intent(this, GameActivity.class);
            intent.putExtra(GameActivity.EXTRA_PACKAGE, pack.getAbsolutePath());
            startActivity(intent);
        } catch (Exception e) {
            logError("启动游戏包失败（" + pack.getAbsolutePath() + "）", e);
            showError("启动失败：" + describe(e));
        }
    }

    private void launchSharedUri(Uri uri) {
        try {
            writeAtomically(getFilesDir().toPath().resolve("pending-uri.txt"), uri.toString());
            new File(getFilesDir(), DIRECTORY_FILE).delete();
            new File(getFilesDir(), "selected-package.txt").delete();
        } catch (IOException e) {
            logError("保存共享文件授权失败", e);
            showError("无法保存授权信息：" + describe(e));
            return;
        }
        Intent intent = new Intent(this, GameActivity.class);
        intent.setData(uri);
        intent.putExtra("ngal_uri", uri.toString());
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        try {
            startActivity(intent);
        } catch (Exception e) {
            logError("启动共享包失败（" + uri + "）", e);
            showError("启动失败：" + describe(e));
        }
    }

    private File importGame(Game game, String fallback, boolean allowEncrypted) throws Exception {
        Path library = Files.createDirectories(getFilesDir().toPath().resolve("games"));
        MessageDigest hash = MessageDigest.getInstance("SHA-256");
        Path staged = Files.createTempFile(library, "import-", ".tmp");
        try {
            try (FileOutputStream stream = new FileOutputStream(staged.toFile())) {
                DigestOutputStream output = new DigestOutputStream(stream, hash);
                if (game.projectId == null) {
                    try (InputStream input = open(game.uri)) { copy(input, output); }
                } else {
                    try (ZipOutputStream zip = new ZipOutputStream(output)) {
                        zipProject(game.uri, game.projectId, "", zip, new HashSet<>(), 0);
                        zip.finish();
                        stream.getFD().sync();
                    }
                }
                if (game.projectId == null) stream.getFD().sync();
            }
            String title = packageTitle(staged.toFile(), fallback, allowEncrypted);
            StringBuilder id = new StringBuilder();
            for (byte b : hash.digest()) {
                id.append(Character.forDigit((b & 255) >>> 4, 16));
                id.append(Character.forDigit(b & 15, 16));
            }
            Path directory = Files.createDirectories(library.resolve(id.toString()));
            Path target = directory.resolve("game.ngal");
            writeAtomically(directory.resolve("title.txt"), title);
            Files.move(staged, target, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            return target.toFile();
        } finally {
            Files.deleteIfExists(staged);
        }
    }

    private void zipProject(Uri tree, String id, String prefix, ZipOutputStream zip, Set<String> seen,
                            int depth) throws IOException {
        if (depth > 32 || !seen.add(id)) throw new IOException("Invalid project directory tree");
        for (Document document : children(tree, id)) {
            String name = document.name;
            if (name.isEmpty() || name.equals(".") || name.equals("..") || name.contains("/")
                    || name.contains("\\") || name.indexOf('\0') >= 0) {
                throw new IOException("Invalid project file name");
            }
            String path = prefix + name;
            if (document.directory) zipProject(tree, document.id, path + "/", zip, seen, depth + 1);
            else {
                ZipEntry entry = new ZipEntry(path);
                entry.setTime(0L);
                zip.putNextEntry(entry);
                try (InputStream input = open(documentUri(tree, document.id))) { copy(input, zip); }
                zip.closeEntry();
            }
        }
    }

    private static String packageTitle(File file, String fallback, boolean allowEncrypted) throws Exception {
        if (allowEncrypted) {
            try (InputStream input = Files.newInputStream(file.toPath())) {
                if (input.read() == 'N' && input.read() == 'G' && input.read() == 'A' && input.read() == 'L') {
                    int version = input.read();
                    if ((version == 2 || version == 3) && input.read() == 0 && input.read() == 0
                            && input.read() == 0 && input.read() != -1) return fallback;
                    throw new IOException("Invalid encrypted package header");
                }
            }
        }
        try (ZipFile zip = new ZipFile(file)) {
            ZipEntry config = zip.getEntry(CONFIG);
            if (config == null || config.isDirectory()) throw new IOException("Missing " + CONFIG);
            try (InputStream input = zip.getInputStream(config)) { return configTitle(input, fallback); }
        }
    }

    private static String configTitle(InputStream input, String fallback) throws Exception {
        String title = new JSONObject(new String(readSmall(input), StandardCharsets.UTF_8))
                .optString("title", "").trim();
        return title.isEmpty() ? fallback : title;
    }

    private static byte[] readSmall(File file) throws IOException {
        try (InputStream input = Files.newInputStream(file.toPath())) { return readSmall(input); }
    }

    private static byte[] readSmall(InputStream input) throws IOException {
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        byte[] buffer = new byte[4096];
        int count;
        while ((count = input.read(buffer)) != -1) {
            if (output.size() + count > 256 * 1024) throw new IOException("Metadata too large");
            output.write(buffer, 0, count);
        }
        return output.toByteArray();
    }

    private static void copy(InputStream input, OutputStream output) throws IOException {
        byte[] buffer = new byte[64 * 1024];
        int count;
        while ((count = input.read(buffer)) != -1) {
            checkInterrupted();
            output.write(buffer, 0, count);
        }
    }

    private static void checkInterrupted() throws IOException {
        if (Thread.currentThread().isInterrupted()) throw new IOException("Operation interrupted");
    }

    private static void writeAtomically(Path target, String value) throws IOException {
        Path staged = Files.createTempFile(target.getParent(), "write-", ".tmp");
        try {
            try (FileOutputStream output = new FileOutputStream(staged.toFile())) {
                output.write(value.getBytes(StandardCharsets.UTF_8));
                output.getFD().sync();
            }
            Files.move(staged, target, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
        } finally {
            Files.deleteIfExists(staged);
        }
    }

    private static boolean supportedName(String name) {
        if (name == null) return false;
        String lower = name.toLowerCase(Locale.ROOT);
        return lower.endsWith(".ngal") || lower.endsWith(".zip");
    }

    private static String baseName(String name) { return name.substring(0, name.lastIndexOf('.')); }
    private boolean active() { return !isFinishing() && !isDestroyed(); }
    private void showError(int message) { Toast.makeText(this, message, Toast.LENGTH_LONG).show(); }

    private void showError(String message) { Toast.makeText(this, message, Toast.LENGTH_LONG).show(); }

    private void openFailed(String message) {
        if (!active()) return;
        opening = false;
        importButton.setEnabled(true);
        Toast.makeText(this, message, Toast.LENGTH_LONG).show();
        scanGames();
    }

    private static final class Document {
        final String id;
        final String name;
        final boolean directory;

        Document(String id, String name, boolean directory) {
            this.id = id;
            this.name = name;
            this.directory = directory;
        }
    }

    private static final class Game {
        final String title;
        final File pack;
        final File directory;
        final Uri uri;
        final String projectId;
        final String source;
        Bitmap icon;

        Game(String title, File pack, File directory, Uri uri, String projectId, String source) {
            this.title = title;
            this.pack = pack;
            this.directory = directory;
            this.uri = uri;
            this.projectId = projectId;
            this.source = source;
        }
    }
}
