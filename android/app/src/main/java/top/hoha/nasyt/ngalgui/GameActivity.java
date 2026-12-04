package top.hoha.nasyt.ngalgui;

import android.app.NativeActivity;
import android.app.AlertDialog;
import android.view.inputmethod.InputMethodManager;
import android.content.Context;
import android.widget.EditText;
import android.view.inputmethod.EditorInfo;
import android.view.WindowManager;
import android.text.InputType;

public final class GameActivity extends NativeActivity {
    static final String EXTRA_PACKAGE = "ngal_package";


    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (!focused) return;
        if (android.os.Build.VERSION.SDK_INT >= 30) {
            android.view.WindowInsetsController controller = getWindow().getInsetsController();
            if (controller != null) {
                controller.setSystemBarsBehavior(android.view.WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                controller.hide(android.view.WindowInsets.Type.systemBars());
            }
        } else {
            getWindow().getDecorView().setSystemUiVisibility(
                    android.view.View.SYSTEM_UI_FLAG_FULLSCREEN
                    | android.view.View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                    | android.view.View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
        }
    }

    static { System.loadLibrary("ngal_gui"); }

    private native boolean nativeBackPressed();
    public native void nativeTextInputResult(String text);

    public void showNativeInput(String initialText) {
        runOnUiThread(() -> {
            EditText input = new EditText(this);
            input.setSingleLine(true);
            input.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
            input.setImeOptions(EditorInfo.IME_ACTION_DONE);
            input.setText(initialText == null ? "" : initialText);
            input.setSelection(input.length());
            AlertDialog dialog = new AlertDialog.Builder(this)
                    .setTitle("请输入内容")
                    .setView(input)
                    .setNegativeButton("取消", (d, w) -> nativeTextInputResult(null))
                    .setPositiveButton("确定", (d, w) -> nativeTextInputResult(input.getText().toString()))
                    .create();
            dialog.setOnCancelListener(d -> nativeTextInputResult(null));
            dialog.setOnShowListener(d -> {
                input.requestFocus();
                input.postDelayed(() -> {
                    InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
                    if (imm != null) imm.showSoftInput(input, InputMethodManager.SHOW_IMPLICIT);
                }, 200);
            });
            dialog.show();
            dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE
                    | WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        });
    }

    @Override
    public void onBackPressed() {
        if (!nativeBackPressed()) {
            finish();
        }
    }
}
