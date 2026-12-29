package com.soundshed.rune;

import android.Manifest;
import android.content.ActivityNotFoundException;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.AssetManager;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.system.ErrnoException;
import android.system.Os;
import android.util.Log;
import android.view.WindowInsets;
import android.view.WindowManager;

import com.soundshed.audio.ClockFloor;
import com.soundshed.audio.MidiDevices;
import com.soundshed.audio.UsbAudioPath;

import dev.rune.RuneActivity;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;

/**
 * Soundshed Guitar's Rust Rune UI for Android. Rune's own activity draws the UI and takes the input
 * (libsoundshed_nano_rune_ui.so); this one adds what the engine needs (libsoundshed_rune_bridge.so):
 * its files on disk, the microphone permission, and the audio device while the app is on screen.
 * See docs/plans/rune-android.md.
 */
public final class SoundshedRuneActivity extends RuneActivity {
    private static final String TAG = "SoundshedRune";
    private static final int AUDIO_PERMISSION_REQUEST = 1;
    private static final long AUDIO_POLL_MS = 100;
    /** Between the UI and Android's navigation buttons, so a tap at the edge hits what it aims at. */
    private static final int NAVIGATION_GAP_DP = 12;
    /** A navigation bar at least this thick has buttons: a gesture handle's is thinner. */
    private static final int NAVIGATION_BUTTONS_DP = 40;

    /** For {@link #openUrl}, which the engine calls with no activity in hand. */
    private static Context appContext;

    static {
        // Before Rune loads the UI's library, which then finds this one already loaded.
        System.loadLibrary("soundshed_rune_bridge");
    }

    private static native void nativeSetAudio(boolean wanted, boolean withInput);
    private static native void nativePollAudio(long nowMillis);

    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable audioPoll = new Runnable() {
        @Override
        public void run() {
            nativePollAudio(SystemClock.uptimeMillis());
            handler.postDelayed(this, AUDIO_POLL_MS);
        }
    };
    private UsbAudioPath usbAudioPath;
    private MidiDevices midiDevices;
    private ClockFloor clockFloor;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        appContext = getApplicationContext();
        // Before Rune's activity makes the UI, which starts the engine: both read these.
        File ui = new File(getFilesDir(), "ui");
        unpackAssets(ui);
        File profile = new File(getFilesDir(), "profile");
        //noinspection ResultOfMethodCallIgnored
        profile.mkdirs();
        setEnvironment("SOUNDSHED_RUNE_ASSETS", ui);
        setEnvironment("SOUNDSHED_RUNE_PROFILE", profile);
        setEnvironment("HOME", getFilesDir());
        setEnvironment("TMPDIR", getCacheDir());

        super.onCreate(savedInstanceState);
        if (Build.VERSION.SDK_INT >= 30) {
            // Rune's view keeps the UI clear of the insets it is given, which come through its parent.
            findViewById(android.R.id.content).setOnApplyWindowInsetsListener(
                    (view, insets) -> withNavigationGap(insets));
        }
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);

        clockFloor = new ClockFloor(this);

        // Before audio opens: whether a USB interface rules out AAudio's MMAP path.
        usbAudioPath = new UsbAudioPath(this);
        usbAudioPath.start();
        midiDevices = new MidiDevices(this);
        midiDevices.start();
    }

    @Override
    protected void onStart() {
        super.onStart();
        if (hasMicrophone()) {
            startAudio(true);
        } else {
            requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO},
                    AUDIO_PERMISSION_REQUEST);
        }
    }

    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions,
                                           int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        if (requestCode != AUDIO_PERMISSION_REQUEST) return;
        boolean granted = hasMicrophone();
        if (!granted) Log.w(TAG, "Microphone permission denied: output only");
        startAudio(granted);
    }

    @Override
    protected void onResume() {
        super.onResume();
        clockFloor.hold();
    }

    @Override
    protected void onPause() {
        clockFloor.release();
        super.onPause();
    }

    @Override
    protected void onStop() {
        handler.removeCallbacks(audioPoll);
        nativeSetAudio(false, false);
        super.onStop();
    }

    @Override
    protected void onDestroy() {
        if (midiDevices != null) midiDevices.stop();
        if (usbAudioPath != null) usbAudioPath.stop();
        if (clockFloor != null) clockFloor.close();
        super.onDestroy();
    }

    /** API 30 and later. */
    private WindowInsets withNavigationGap(WindowInsets insets) {
        Insets bar = insets.getInsets(WindowInsets.Type.navigationBars());
        return new WindowInsets.Builder(insets)
                .setInsets(WindowInsets.Type.navigationBars(), Insets.of(withGap(bar.left),
                        withGap(bar.top), withGap(bar.right), withGap(bar.bottom)))
                .build();
    }

    private int withGap(int barPixels) {
        float density = getResources().getDisplayMetrics().density;
        return barPixels >= NAVIGATION_BUTTONS_DP * density
                ? barPixels + Math.round(NAVIGATION_GAP_DP * density) : barPixels;
    }

    private boolean hasMicrophone() {
        return checkSelfPermission(Manifest.permission.RECORD_AUDIO)
                == PackageManager.PERMISSION_GRANTED;
    }

    private void startAudio(boolean withInput) {
        nativeSetAudio(true, withInput);
        handler.removeCallbacks(audioPoll);
        handler.post(audioPoll);
    }

    /** Called by the engine, on any thread. */
    @SuppressWarnings("unused")
    private static void openUrl(byte[] utf8) {
        Uri url = Uri.parse(new String(utf8, StandardCharsets.UTF_8));
        try {
            appContext.startActivity(new Intent(Intent.ACTION_VIEW, url)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        } catch (ActivityNotFoundException e) {
            Log.w(TAG, "No app opens links", e);
        }
    }

    private static void setEnvironment(String name, File value) {
        try {
            Os.setenv(name, value.getAbsolutePath(), true);
        } catch (ErrnoException e) {
            throw new IllegalStateException(e);
        }
    }

    // --- Assets ---

    /**
     * Copies assets/ui (the UI's pictures and data, the factory presets, the demo clips) to
     * files/ui, once for each install or update: the UI and the engine read them as files.
     */
    private void unpackAssets(File target) {
        String stamp;
        try {
            stamp = Long.toString(
                    getPackageManager().getPackageInfo(getPackageName(), 0).lastUpdateTime);
        } catch (PackageManager.NameNotFoundException e) {
            throw new IllegalStateException(e);
        }
        File stampFile = new File(target, ".unpacked");
        try {
            if (stampFile.isFile() && stamp.equals(new String(
                    Files.readAllBytes(stampFile.toPath()), StandardCharsets.UTF_8))) {
                return;
            }
        } catch (IOException ignored) {
            // Unpack again.
        }

        long started = SystemClock.uptimeMillis();
        deleteTree(target);
        try {
            int files = copyAssetTree(getAssets(), "ui", target);
            Files.write(stampFile.toPath(), stamp.getBytes(StandardCharsets.UTF_8));
            Log.i(TAG, "Unpacked " + files + " files in "
                    + (SystemClock.uptimeMillis() - started) + " ms");
        } catch (IOException e) {
            Log.e(TAG, "Unpacking the UI's files failed", e);
        }
    }

    /** Returns how many files it copied. */
    private static int copyAssetTree(AssetManager assets, String path, File target)
            throws IOException {
        String[] children = assets.list(path);
        if (children != null && children.length > 0) {
            //noinspection ResultOfMethodCallIgnored
            target.mkdirs();
            int files = 0;
            for (String child : children) {
                files += copyAssetTree(assets, path + "/" + child, new File(target, child));
            }
            return files;
        }
        try (InputStream in = assets.open(path); OutputStream out = new FileOutputStream(target)) {
            byte[] buffer = new byte[64 * 1024];
            int n;
            while ((n = in.read(buffer)) > 0) out.write(buffer, 0, n);
        }
        return 1;
    }

    private static void deleteTree(File file) {
        File[] children = file.listFiles();
        if (children != null) {
            for (File child : children) deleteTree(child);
        }
        //noinspection ResultOfMethodCallIgnored
        file.delete();
    }
}
