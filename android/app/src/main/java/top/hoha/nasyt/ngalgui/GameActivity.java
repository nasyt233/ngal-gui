package top.hoha.nasyt.ngalgui;

import android.app.NativeActivity;

public final class GameActivity extends NativeActivity {
    static final String EXTRA_PACKAGE = "ngal_package";

    static {
        System.loadLibrary("ngal_gui");
    }

    private native void nativeBackPressed();

    @Override
    public void onBackPressed() {
        nativeBackPressed();
    }
}
