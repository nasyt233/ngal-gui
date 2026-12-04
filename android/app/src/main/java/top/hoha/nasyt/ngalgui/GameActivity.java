package top.hoha.nasyt.ngalgui;

import android.app.NativeActivity;
import android.app.AlertDialog;
import android.content.Context;
import android.text.InputType;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;

public final class GameActivity extends NativeActivity {
    static final String EXTRA_PACKAGE = "ngal_package";
    static final String EXTRA_URI = "ngal_uri";
    private static final String PENDING_INPUT = "pending-input.txt";

    static {
        System.loadLibrary("ngal_gui");
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (!focused) return;
        if (android.os.Build.VERSION.SDK_INT >= 30) {
            android.view.WindowInsetsController controller = getWindow().getInsetsController();
            if (controller != null) {
                controller.setSystemBarsBehavior(
                        android.view.WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                controller.hide(android.view.WindowInsets.Type.systemBars());
            }
        } else {
            getWindow().getDecorView().setSystemUiVisibility(
                    android.view.View.SYSTEM_UI_FLAG_FULLSCREEN
                    | android.view.View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                    | android.view.View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
        }
    }

    private native boolean nativeBackPressed();

    private volatile String lastReadError;

    /** 最近一次读取共享文件失败的原因，供原生层显示具体错误。 */
    public String lastReadError() {
        return lastReadError;
    }

    /** Reads a SAF package through ContentResolver so shared games run without copying. */
    public byte[] readPackageBytes(String uriText) {
        lastReadError = null;
        try (InputStream input = getContentResolver().openInputStream(android.net.Uri.parse(uriText));
             ByteArrayOutputStream output = new ByteArrayOutputStream()) {
            if (input == null) {
                lastReadError = "系统返回了空文件流（文件可能已被移动或删除）";
                recordError(uriText, lastReadError);
                return null;
            }
            byte[] buffer = new byte[64 * 1024];
            int count;
            while ((count = input.read(buffer)) != -1) output.write(buffer, 0, count);
            return output.toByteArray();
        } catch (Exception error) {
            lastReadError = error.getClass().getSimpleName()
                    + (error.getMessage() == null ? "" : "：" + error.getMessage());
            android.util.Log.e("GameActivity", "Could not read shared package", error);
            recordError(uriText, lastReadError);
            return null;
        }
    }

    /** 把读取失败写入应用内部的 errors.log，游戏库设置里可直接查看。 */
    private void recordError(String uriText, String reason) {
        String line = new java.text.SimpleDateFormat("MM-dd HH:mm:ss", java.util.Locale.ROOT)
                .format(new java.util.Date())
                + "  读取共享文件失败（" + uriText + "）：" + reason + "\n";
        try (FileOutputStream output = new FileOutputStream(new File(getFilesDir(), "errors.log"), true)) {
            output.write(line.getBytes(StandardCharsets.UTF_8));
        } catch (Exception ignored) {
            // 写日志失败不影响错误展示。
        }
    }

    public void showNativeInput(String initialText) {
        showNativeInput(initialText, 0, "请输入内容", false);
    }

    public void showNativeInput(String initialText, int requestId) {
        showNativeInput(initialText, requestId, "请输入内容", false);
    }

    /**
     * 用系统输入法编辑文本。requestId 由原生层决定，确认/取消时原样带回，
     * 这样编辑器可以知道用户改的是哪个输入框。
     *
     * 这里的输入框由系统输入法负责中文组合，egui/winit 在 Android 上收不到这些事件，
     * 所以编辑器里所有文本输入统一走这个对话框。
     */
    public void showNativeInput(String initialText, int requestId, String title, boolean multiline) {
        runOnUiThread(() -> {
            EditText input = new EditText(this);
            input.setSingleLine(!multiline);
            int inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES;
            if (multiline) inputType |= InputType.TYPE_TEXT_FLAG_MULTI_LINE;
            input.setInputType(inputType);
            input.setImeOptions(multiline ? EditorInfo.IME_ACTION_NONE : EditorInfo.IME_ACTION_DONE);
            input.setText(initialText == null ? "" : initialText);
            input.setSelection(input.length());
            if (multiline) {
                input.setMinLines(4);
                input.setGravity(android.view.Gravity.TOP | android.view.Gravity.START);
            }
            android.widget.ScrollView scroll = new android.widget.ScrollView(this);
            scroll.addView(input, new android.widget.FrameLayout.LayoutParams(
                    android.widget.FrameLayout.LayoutParams.MATCH_PARENT,
                    android.widget.FrameLayout.LayoutParams.WRAP_CONTENT));
            String heading = (title == null || title.trim().isEmpty()) ? "请输入内容" : title;
            new AlertDialog.Builder(this)
                    .setTitle(heading)
                    .setView(scroll)
                    .setNegativeButton("取消", (d, w) -> deliverInput(null, requestId))
                    .setPositiveButton("确定", (d, w) -> deliverInput(input.getText().toString(), requestId))
                    .setOnCancelListener(d -> deliverInput(null, requestId))
                    .setOnDismissListener(d -> hideKeyboard(input))
                    .create()
                    .show();
            input.requestFocus();
            input.postDelayed(() -> {
                InputMethodManager imm =
                        (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
                if (imm != null) imm.showSoftInput(input, InputMethodManager.SHOW_IMPLICIT);
            }, 200);
        });
    }

    private void hideKeyboard(EditText input) {
        InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
        if (imm != null) imm.hideSoftInputFromWindow(input.getWindowToken(), 0);
    }

    /**
     * Hands the composed text to the native engine through a small file.
     * This avoids calling back into JNI from a dialog callback, which was crashing.
     */
    private void deliverInput(String text, int requestId) {
        File target = new File(getFilesDir(), PENDING_INPUT);
        File temp = new File(getFilesDir(), PENDING_INPUT + ".tmp");
        try (FileOutputStream output = new FileOutputStream(temp)) {
            byte marker = text == null ? (byte) 'X' : (byte) 'C';
            output.write(marker);
            output.write(Integer.toString(requestId).getBytes(StandardCharsets.UTF_8));
            output.write('|');
            if (text != null) output.write(text.getBytes(StandardCharsets.UTF_8));
            output.getFD().sync();
        } catch (Exception error) {
            android.util.Log.e("GameActivity", "Could not deliver input", error);
            return;
        }
        if (!temp.renameTo(target)) {
            target.delete();
            temp.renameTo(target);
        }
    }

    @Override
    public void onBackPressed() {
        if (!nativeBackPressed()) {
            finish();
        }
    }
}
