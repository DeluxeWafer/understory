package game.understory.benchmark;

import android.app.Activity;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.SharedPreferences;
import android.graphics.Typeface;
import android.os.BatteryManager;
import android.os.Build;
import android.os.Bundle;
import android.os.PowerManager;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardOpenOption;

/** The first screen: starts the benchmark, then shows the log and shares it. */
public class StartActivity extends Activity {
    private static final String HELP =
            "Measures how fast this device draws a world of bare hills.\n\n"
                    + "1. Plug in the charger and close other apps.\n"
                    + "2. Tap Start and leave the device alone for a minute and a half. "
                    + "The back button cancels.\n"
                    + "3. Tap Share log and send it.\n\n"
                    + "The log has the device's model, but nothing about you. This app has "
                    + "no permission to use the internet.\n";

    private Button share;
    private TextView text;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Button start = new Button(this);
        start.setText("Start");
        start.setOnClickListener(view -> start());
        share = new Button(this);
        share.setText("Share log");
        share.setOnClickListener(view -> share());
        text = new TextView(this);
        text.setTypeface(Typeface.MONOSPACE);
        text.setTextSize(11);
        text.setTextIsSelectable(true);

        LinearLayout column = new LinearLayout(this);
        column.setOrientation(LinearLayout.VERTICAL);
        int margin = (int) (16 * getResources().getDisplayMetrics().density);
        column.setPadding(margin, margin, margin, margin);
        // Newer Android versions draw apps behind the system's bars otherwise.
        column.setFitsSystemWindows(true);
        column.addView(start);
        column.addView(share);
        ScrollView scroll = new ScrollView(this);
        scroll.addView(text);
        column.addView(scroll);
        setContentView(column);
        showLog();
    }

    private void start() {
        // Kept in a file: Android may end this process during the benchmark.
        File last = newestLog();
        notes().edit()
                .putString("before", condition())
                .putString("last", last == null ? "" : last.getName())
                .apply();
        startActivityForResult(new Intent(this, BenchmarkActivity.class), 0);
    }

    /** The benchmark has closed, whether it finished or not. */
    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        File log = newestLog();
        if (log == null || log.getName().equals(notes().getString("last", ""))) {
            text.setText("The benchmark stopped before it could write a log.\n\n" + device());
            share.setEnabled(false);
            return;
        }
        String lines = "\r\n" + device()
                + "Before:      " + notes().getString("before", "unknown") + "\r\n"
                + "After:       " + condition() + "\r\n";
        try {
            Files.write(log.toPath(), lines.getBytes(StandardCharsets.UTF_8),
                    StandardOpenOption.APPEND);
        } catch (IOException error) {
            // The rest of the log is still useful.
        }
        showLog();
    }

    private void showLog() {
        File log = newestLog();
        share.setEnabled(log != null);
        text.setText(log == null ? HELP : HELP + "\nThe last log:\n\n" + read(log));
    }

    private void share() {
        Intent send = new Intent(Intent.ACTION_SEND)
                .setType("text/plain")
                .putExtra(Intent.EXTRA_SUBJECT, "understory benchmark log")
                .putExtra(Intent.EXTRA_TEXT, read(newestLog()));
        startActivity(Intent.createChooser(send, "Share log"));
    }

    private SharedPreferences notes() {
        return getSharedPreferences("notes", MODE_PRIVATE);
    }

    /** The names have the date and time in them, so the last one is the newest. */
    private File newestLog() {
        File newest = null;
        File[] files = getFilesDir().listFiles((folder, name) -> name.startsWith("benchmark-"));
        for (File file : files == null ? new File[0] : files) {
            if (newest == null || file.getName().compareTo(newest.getName()) > 0) {
                newest = file;
            }
        }
        return newest;
    }

    private static String read(File file) {
        try {
            return new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8);
        } catch (IOException error) {
            return "The log can't be read.";
        }
    }

    private static String device() {
        String chip = Build.VERSION.SDK_INT >= 31
                ? Build.SOC_MANUFACTURER + " " + Build.SOC_MODEL
                : Build.HARDWARE;
        return "Device:      " + Build.MANUFACTURER + " " + Build.MODEL + ", chip " + chip + "\r\n"
                + "Android:     " + Build.VERSION.RELEASE + ", runs "
                + String.join(" ", Build.SUPPORTED_ABIS) + "\r\n";
    }

    /** Battery and heat. A warm device slows itself down. */
    private String condition() {
        Intent battery = registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
        String line = "unknown power";
        if (battery != null) {
            boolean plugged = battery.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0;
            float degrees = battery.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0) / 10f;
            int level = battery.getIntExtra(BatteryManager.EXTRA_LEVEL, 0);
            line = (plugged ? "plugged in" : "on battery") + ", battery " + level + "% at "
                    + degrees + " degrees C";
        }
        PowerManager power = getSystemService(PowerManager.class);
        if (power.isPowerSaveMode()) {
            line += ", POWER SAVING ON";
        }
        if (Build.VERSION.SDK_INT >= 29) {
            String[] names = {"no", "light", "moderate", "severe", "critical", "emergency",
                "shutdown"};
            int heat = Math.min(power.getCurrentThermalStatus(), names.length - 1);
            line += ", " + names[heat] + " slowing down from heat";
        }
        return line;
    }
}
