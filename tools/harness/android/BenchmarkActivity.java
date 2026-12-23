package game.understory.benchmark;

import android.app.NativeActivity;
import android.os.Bundle;
import android.os.Process;
import android.view.View;
import android.view.WindowManager;

/** The window that the Rust program draws in. Android loads the program itself. */
public class BenchmarkActivity extends NativeActivity {
    @Override
    protected void onCreate(Bundle state) {
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        super.onCreate(state);
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) {
            getWindow().getDecorView().setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                            | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_FULLSCREEN);
        }
    }

    @Override
    protected void onDestroy() {
        // Waits until the Rust program has ended.
        super.onDestroy();
        if (isFinishing()) {
            // The next run needs a new process.
            Process.killProcess(Process.myPid());
        }
    }
}
