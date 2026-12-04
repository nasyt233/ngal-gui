package top.hoha.nasyt.ngalgui;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.SharedPreferences;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Bundle;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.util.Log;
import android.view.Gravity;
import android.widget.Button;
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
import java.util.ArrayList;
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
    private static final int READ = Intent.FLAG_GRANT_READ_URI_PERMISSION;
    private static final String FOLDER_URI = "shared_folder_uri";
    private static final String AUTO_SCAN = "auto_scan";
    private static final String CONFIG = "assets/game.json";
    private static final String TAG = "PackagePickerActivity";
    private final ExecutorService worker = Executors.newSingleThreadExecutor();
    private LinearLayout gameList;
    private TextView status;
    private Button importButton;
    private int scanGeneration;
    private boolean opening;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        buildLibrary();
        if (state == null && preferences().getString(FOLDER_URI, null) == null) {
            new AlertDialog.Builder(this).setTitle("选择共享游戏目录")
                    .setMessage("请选择共享存储中的 ngal 文件夹。如果没有，请在系统选择器中新建 ngal 文件夹；也可以跳过，直接导入游戏。")
                    .setNegativeButton("暂不选择", null)
                    .setPositiveButton("选择目录", (dialog, which) -> pickFolder()).show();
        }
    }

    @Override protected void onResume() {
        super.onResume();
        if (preferences().getBoolean(AUTO_SCAN, true)) scanGames();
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
        new AlertDialog.Builder(this).setTitle("设置")
                .setMultiChoiceItems(new String[]{"自动扫描游戏"},
                        new boolean[]{preferences().getBoolean(AUTO_SCAN, true)},
                        (dialog, which, enabled) -> {
                            preferences().edit().putBoolean(AUTO_SCAN, enabled).apply();
                            if (enabled) scanGames();
                        })
                .setPositiveButton("完成", null).show();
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
            openGame(new Game(null, null, uri, null), true);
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
                        Game game = new Game(packageTitle(pack, fallback, true), pack, null, null);
                        game.icon = packageLogo(pack);
                        games.add(game);
                    } catch (Exception e) { Log.w(TAG, "Skipping unreadable private package", e); }
                }
            }
            String warning = "";
            if (saved != null) {
                try {
                    Uri tree = Uri.parse(saved);
                    scanTree(tree, DocumentsContract.getTreeDocumentId(tree), "ngal", games, new HashSet<>(), 0);
                } catch (Exception e) {
                    Log.w(TAG, "Could not scan shared folder", e);
                    warning = " · 无法扫描共享目录，请检查权限或重新选择";
                }
            }
            games.sort(Comparator.comparing(game -> game.title.toLowerCase(Locale.ROOT)));
            String summary = (games.isEmpty() ? "还没有游戏" : games.size() + " 个游戏") + warning;
            runOnUiThread(() -> {
                if (!active() || generation != scanGeneration || opening) return;
                status.setText(summary);
                gameList.removeAllViews();
                for (Game game : games) addGame(game);
            });
        });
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
        info.addView(label(game.file != null ? "本机游戏" : "共享目录 · 直接运行", 12,
                Color.rgb(132, 150, 164), false));
        row.addView(info, new LinearLayout.LayoutParams(0, -2, 1));

        Button open = action("打开", true, () -> openGame(game, false));
        row.addView(open, new LinearLayout.LayoutParams(dp(76), dp(42)));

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
                Game game = new Game(title, null, tree, id);
                if (logo != null) game.icon = readDocumentImage(tree, id, logo);
                games.add(game);
                return;
            }
        }
        for (Document document : documents) {
            if (document.directory) scanTree(tree, document.id, document.name, games, seen, depth + 1);
            else if (supportedName(document.name)) {
                games.add(new Game(baseName(document.name), null, documentUri(tree, document.id), null));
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
        if (game.projectId == null && game.uri != null) {
            if (!manual) { launchSharedUri(game.uri); return; }
            String name = displayName(game.uri);
            if (!supportedName(name)) { showError(R.string.package_import_failed); return; }
            launchSharedUri(game.uri);
            return;
        }
        opening = true;
        importButton.setEnabled(false);
        status.setText(game.file == null ? "正在导入游戏…" : "正在打开游戏…");
        worker.execute(() -> {
            try {
                String name = manual ? displayName(game.uri) : game.title;
                if (manual && !supportedName(name)) {
                    runOnUiThread(() -> openFailed("请选择 .ngal 或 .zip 文件。"));
                    return;
                }
                File pack = game.file != null ? game.file : importGame(game, manual ? baseName(name) : name,
                        !manual || name.toLowerCase(Locale.ROOT).endsWith(".ngal"));
                checkInterrupted();
                writeAtomically(getFilesDir().toPath().resolve("selected-package.txt"), pack.getAbsolutePath());
                runOnUiThread(() -> {
                    if (!active()) return;
                    opening = false;
                    importButton.setEnabled(true);
                    new File(getFilesDir(), "pending-uri.txt").delete();
                    Intent intent = new Intent(this, GameActivity.class);
                    intent.putExtra(GameActivity.EXTRA_PACKAGE, pack.getAbsolutePath());
                    startActivity(intent);
                });
            } catch (Exception e) {
                Log.w(TAG, "Could not open game", e);
                runOnUiThread(() -> openFailed(getString(R.string.package_import_failed)));
            }
        });
    }

    private void launchSharedUri(Uri uri) {
        try {
            writeAtomically(getFilesDir().toPath().resolve("pending-uri.txt"), uri.toString());
        } catch (IOException e) {
            showError(R.string.package_import_failed);
            return;
        }
        Intent intent = new Intent(this, GameActivity.class);
        intent.setData(uri);
        intent.putExtra("ngal_uri", uri.toString());
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        startActivity(intent);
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
        final File file;
        final Uri uri;
        final String projectId;
        Bitmap icon;

        Game(String title, File file, Uri uri, String projectId) {
            this.title = title;
            this.file = file;
            this.uri = uri;
            this.projectId = projectId;
        }
    }
}
