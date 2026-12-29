package com.soundshed.audio;

import android.content.Context;
import android.content.SharedPreferences;
import android.media.midi.MidiDevice;
import android.media.midi.MidiDeviceInfo;
import android.media.midi.MidiInputPort;
import android.media.midi.MidiManager;
import android.media.midi.MidiOutputPort;
import android.media.midi.MidiReceiver;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.Closeable;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * The MIDI devices of the Android apps that play through Oboe directly: Nano Q's and the Rust Rune
 * UI's. Soundshed Guitar's own app has JUCE's instead. The native half is
 * nanoq/android/native/MidiDevices.cpp, which each of those apps builds into its library.
 *
 * USB and Bluetooth devices are listened to as soon as they are connected, unless the user has
 * turned one off. A port that belongs to another app starts off, since opening one starts that app.
 * What the user chooses is kept by the port's name: Android numbers devices afresh each time.
 *
 * "Input" and "output" are the app's here. Android names ports from the device's side, so the app
 * listens to a device's output ports.
 *
 * Everything runs on the main thread but {@link Input#onSend}, which has a thread for each port.
 */
public final class MidiDevices {
    private static final String TAG = "SoundshedMidi";
    private static final String INPUT_KEY = "input:";
    private static final String SETTING_KEY = "setting:";

    private native void nativeAttach();
    private native void nativeDetach();
    private static native void nativeDevicesChanged();
    private static native long nativeCreateParser();
    private static native void nativeDestroyParser(long parser);
    private static native void nativeReceive(long parser, byte[] bytes, int offset, int count);

    /** One port as the user sees it. */
    private static final class Port {
        final MidiDeviceInfo device;
        final int number;
        final String name;

        Port(MidiDeviceInfo device, int number, String name) {
            this.device = device;
            this.number = number;
            this.name = name;
        }
    }

    /** One open input port, and the state of the bytes coming from it. */
    private static final class Input extends MidiReceiver {
        private final MidiOutputPort port;
        private long parser = nativeCreateParser();

        Input(MidiOutputPort port) {
            this.port = port;
            port.connect(this);
        }

        @Override
        public synchronized void onSend(byte[] bytes, int offset, int count, long timestamp) {
            if (parser != 0) nativeReceive(parser, bytes, offset, count);
        }

        void close() {
            closeQuietly(port);
            synchronized (this) {
                nativeDestroyParser(parser);
                parser = 0;
            }
        }
    }

    /** A device something is wanted from. {@code device} is null until Android has opened it. */
    private static final class Connection {
        MidiDevice device;
        boolean failed;
        final Map<Integer, Input> inputs = new HashMap<>();
        final Set<Integer> failedInputs = new HashSet<>();

        void close() {
            for (Input input : inputs.values()) input.close();
            inputs.clear();
            closeQuietly(device);
            device = null;
        }
    }

    private final MidiManager manager;
    private final SharedPreferences settings;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Map<Integer, Connection> connections = new HashMap<>();
    private List<Port> inputs = new ArrayList<>();
    private List<Port> outputs = new ArrayList<>();
    private boolean started;

    private String outputName = "";
    private int outputDeviceId = -1;
    private MidiInputPort outputPort;

    private final MidiManager.DeviceCallback callback = new MidiManager.DeviceCallback() {
        @Override
        public void onDeviceAdded(MidiDeviceInfo device) {
            refresh();
        }

        @Override
        public void onDeviceRemoved(MidiDeviceInfo device) {
            refresh();
        }
    };

    public MidiDevices(Context context) {
        manager = (MidiManager) context.getSystemService(Context.MIDI_SERVICE);
        settings = context.getSharedPreferences("midi_devices", Context.MODE_PRIVATE);
    }

    /** Once the app's native library is loaded. */
    public void start() {
        if (started) return;
        started = true;
        nativeAttach();
        if (manager == null) {
            Log.i(TAG, "This device has no MIDI");
            return;
        }
        manager.registerDeviceCallback(callback, handler);
        refresh();
    }

    public void stop() {
        if (!started) return;
        started = false;
        if (manager != null) manager.unregisterDeviceCallback(callback);
        closeOutput();
        for (Connection connection : connections.values()) connection.close();
        connections.clear();
        nativeDetach();
    }

    // --- Called by the native half, on the main thread ---

    /** {"inputs": [{"name", "enabled"}], "outputs": [name]}, as UTF-8. */
    @SuppressWarnings("unused")
    private byte[] state() throws JSONException {
        JSONArray in = new JSONArray();
        for (Port port : inputs) {
            in.put(new JSONObject().put("name", port.name)
                    .put("enabled", isWanted(port) && !hasFailed(port)));
        }
        JSONArray out = new JSONArray();
        for (Port port : outputs) out.put(port.name);
        return utf8(new JSONObject().put("inputs", in).put("outputs", out).toString());
    }

    @SuppressWarnings("unused")
    private void setInputEnabled(byte[] name, boolean enabled) {
        String wanted = text(name);
        settings.edit().putBoolean(INPUT_KEY + wanted, enabled).apply();
        // Turning one on again is how to try one that would not open.
        for (Port port : inputs) {
            if (!port.name.equals(wanted)) continue;
            Connection connection = connections.get(port.device.getId());
            if (connection == null) continue;
            connection.failedInputs.remove(port.number);
            if (connection.failed) connections.remove(port.device.getId());
        }
        connect();
    }

    /** "" closes the output. False if there is no such port. */
    @SuppressWarnings("unused")
    private boolean setOutput(byte[] name) {
        String wanted = text(name);
        Port port = find(outputs, wanted);
        if (!wanted.equals(outputName)) {
            closeOutput();
            // Choosing one is how to try again one that would not open.
            Connection connection = port != null ? connections.get(port.device.getId()) : null;
            if (connection != null && connection.failed) connections.remove(port.device.getId());
        }
        outputName = wanted;
        connect();
        return port != null;
    }

    @SuppressWarnings("unused")
    private boolean isOutputOpen() {
        return outputPort != null;
    }

    @SuppressWarnings("unused")
    private void send(byte[] message) {
        if (outputPort == null) return;
        try {
            outputPort.send(message, 0, message.length);
        } catch (IOException e) {
            Log.w(TAG, "Sending to " + outputName + " failed", e);
            closeOutput();
        }
    }

    @SuppressWarnings("unused")
    private byte[] readSetting(byte[] key) {
        return utf8(settings.getString(SETTING_KEY + text(key), ""));
    }

    @SuppressWarnings("unused")
    private void writeSetting(byte[] key, byte[] value) {
        settings.edit().putString(SETTING_KEY + text(key), text(value)).apply();
    }

    // --- Ports ---

    /** Lists the ports there are now, lets go of those that went, and opens what is wanted. */
    private void refresh() {
        if (!started) return;
        MidiDeviceInfo[] devices = manager.getDevices();
        inputs = ports(devices, MidiDeviceInfo.PortInfo.TYPE_OUTPUT);
        outputs = ports(devices, MidiDeviceInfo.PortInfo.TYPE_INPUT);

        Set<Integer> present = new HashSet<>();
        for (MidiDeviceInfo device : devices) present.add(device.getId());
        if (!present.contains(outputDeviceId)) closeOutput();
        for (Iterator<Map.Entry<Integer, Connection>> it = connections.entrySet().iterator();
                it.hasNext(); ) {
            Map.Entry<Integer, Connection> entry = it.next();
            if (present.contains(entry.getKey())) continue;
            entry.getValue().close();
            it.remove();
        }

        Log.i(TAG, inputs.size() + " MIDI inputs, " + outputs.size() + " outputs");
        connect();
        nativeDevicesChanged();
    }

    /** Opens the ports that are wanted and closes those that no longer are. */
    private void connect() {
        if (!started || manager == null) return;
        Port output = find(outputs, outputName);

        Map<Integer, MidiDeviceInfo> wanted = new HashMap<>();
        for (Port port : inputs) {
            if (isWanted(port)) wanted.put(port.device.getId(), port.device);
        }
        if (output != null) wanted.put(output.device.getId(), output.device);

        for (Iterator<Map.Entry<Integer, Connection>> it = connections.entrySet().iterator();
                it.hasNext(); ) {
            Map.Entry<Integer, Connection> entry = it.next();
            if (wanted.containsKey(entry.getKey())) continue;
            entry.getValue().close();
            it.remove();
        }
        for (Map.Entry<Integer, MidiDeviceInfo> entry : wanted.entrySet()) {
            if (!connections.containsKey(entry.getKey())) open(entry.getValue());
        }

        for (Port port : inputs) {
            Connection connection = connections.get(port.device.getId());
            if (connection == null || connection.device == null) continue;
            Input open = connection.inputs.get(port.number);
            if (!isWanted(port)) {
                if (open == null) continue;
                open.close();
                connection.inputs.remove(port.number);
                Log.i(TAG, "Stopped listening to " + port.name);
            } else if (open == null && !connection.failedInputs.contains(port.number)) {
                MidiOutputPort source = connection.device.openOutputPort(port.number);
                if (source == null) {
                    Log.w(TAG, port.name + " did not open");
                    connection.failedInputs.add(port.number);
                    nativeDevicesChanged();
                    continue;
                }
                connection.inputs.put(port.number, new Input(source));
                Log.i(TAG, "Listening to " + port.name);
            }
        }

        if (output != null && outputPort == null) {
            Connection connection = connections.get(output.device.getId());
            if (connection == null || connection.device == null) return;
            // Null while another app has it: only one can send to a port.
            outputPort = connection.device.openInputPort(output.number);
            outputDeviceId = outputPort != null ? output.device.getId() : -1;
            if (outputPort != null) Log.i(TAG, "Sending to " + output.name);
        }
    }

    private void open(MidiDeviceInfo info) {
        Connection connection = new Connection();
        connections.put(info.getId(), connection);
        manager.openDevice(info, device -> {
            // Unplugged, turned off, or the app closed, while it was opening.
            if (connections.get(info.getId()) != connection) {
                closeQuietly(device);
                return;
            }
            if (device == null) {
                Log.w(TAG, deviceName(info) + " did not open");
                connection.failed = true;
                nativeDevicesChanged();
                return;
            }
            connection.device = device;
            connect();
        }, handler);
    }

    private void closeOutput() {
        closeQuietly(outputPort);
        outputPort = null;
        outputDeviceId = -1;
    }

    private boolean isWanted(Port port) {
        return settings.getBoolean(INPUT_KEY + port.name,
                port.device.getType() != MidiDeviceInfo.TYPE_VIRTUAL);
    }

    private boolean hasFailed(Port port) {
        Connection connection = connections.get(port.device.getId());
        return connection != null
                && (connection.failed || connection.failedInputs.contains(port.number));
    }

    private static Port find(List<Port> ports, String name) {
        for (Port port : ports) {
            if (port.name.equals(name)) return port;
        }
        return null;
    }

    /** The ports of one direction, each under a name no other has. */
    private static List<Port> ports(MidiDeviceInfo[] devices, int type) {
        List<Port> found = new ArrayList<>();
        for (MidiDeviceInfo device : devices) {
            int count = type == MidiDeviceInfo.PortInfo.TYPE_OUTPUT
                    ? device.getOutputPortCount() : device.getInputPortCount();
            for (MidiDeviceInfo.PortInfo port : device.getPorts()) {
                if (port.getType() != type) continue;
                String name = deviceName(device);
                if (count > 1) {
                    String portName = port.getName();
                    name += " " + (portName == null || portName.isEmpty()
                            ? Integer.toString(port.getPortNumber() + 1) : portName);
                }
                String unique = name;
                for (int n = 2; find(found, unique) != null; n++) unique = name + " (" + n + ")";
                found.add(new Port(device, port.getPortNumber(), unique));
            }
        }
        return found;
    }

    private static String deviceName(MidiDeviceInfo device) {
        Bundle properties = device.getProperties();
        for (String key : new String[] {MidiDeviceInfo.PROPERTY_NAME,
                MidiDeviceInfo.PROPERTY_PRODUCT, MidiDeviceInfo.PROPERTY_MANUFACTURER}) {
            String value = properties.getString(key);
            if (value != null && !value.trim().isEmpty()) return value.trim();
        }
        return "MIDI " + device.getId();
    }

    private static void closeQuietly(Closeable closeable) {
        if (closeable == null) return;
        try {
            closeable.close();
        } catch (IOException e) {
            Log.w(TAG, "Closing a MIDI port failed", e);
        }
    }

    private static byte[] utf8(String text) {
        return text.getBytes(StandardCharsets.UTF_8);
    }

    private static String text(byte[] utf8) {
        return new String(utf8, StandardCharsets.UTF_8);
    }
}
