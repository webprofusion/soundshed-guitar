package com.soundshed.rune;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Map;

/**
 * One HTTP request for the engine (native/AndroidHttp.cpp): {@link #perform} blocks the native
 * worker thread that calls it, and {@link #cancel} cuts it short from another. Text crosses as
 * UTF-8 bytes. Native code reads the fields once perform returns.
 */
final class HttpCall {
    int status;
    /** The answer's headers, one "Name: value" to a line. */
    byte[] headers = new byte[0];
    /** Why there was no answer; empty if there was one. */
    byte[] error = new byte[0];

    private HttpURLConnection connection;
    private boolean cancelled;

    HttpCall() {}

    /** A piece of the body. False stops the transfer. */
    private static native boolean onBody(long sink, byte[] data, int size, long total);

    void perform(byte[] method, byte[] url, byte[] requestHeaders, byte[] body, int timeoutMs,
                 long sink) {
        HttpURLConnection http = null;
        try {
            http = (HttpURLConnection) new URL(text(url)).openConnection();
            http.setRequestMethod(text(method));
            http.setConnectTimeout(timeoutMs);
            http.setReadTimeout(timeoutMs);
            http.setUseCaches(false);
            for (String line : text(requestHeaders).split("\n")) {
                int colon = line.indexOf(": ");
                if (colon > 0) {
                    http.setRequestProperty(line.substring(0, colon), line.substring(colon + 2));
                }
            }
            synchronized (this) {
                if (cancelled) return;
                connection = http;
            }
            if (body != null) {
                http.setDoOutput(true);
                http.setFixedLengthStreamingMode(body.length);
                try (OutputStream out = http.getOutputStream()) {
                    out.write(body);
                }
            }

            int code = http.getResponseCode();
            headers = headerLines(http).getBytes(StandardCharsets.UTF_8);
            // An error's body is the server's explanation, which the engine shows.
            try (InputStream in = code >= 400 ? http.getErrorStream() : http.getInputStream()) {
                if (in != null && !read(in, http.getContentLengthLong(), sink)) {
                    throw new IOException("Stopped");
                }
            }
            status = code;
        } catch (IOException | RuntimeException e) {
            String message = e.getMessage();
            error = (message != null && !message.isEmpty() ? message : e.toString())
                    .getBytes(StandardCharsets.UTF_8);
        } finally {
            synchronized (this) {
                connection = null;
            }
            if (http != null) http.disconnect();
        }
    }

    void cancel() {
        HttpURLConnection http;
        synchronized (this) {
            cancelled = true;
            http = connection;
        }
        if (http != null) http.disconnect();
    }

    private static boolean read(InputStream in, long total, long sink) throws IOException {
        byte[] buffer = new byte[64 * 1024];
        int n;
        while ((n = in.read(buffer)) >= 0) {
            if (n > 0 && !onBody(sink, buffer, n, total)) return false;
        }
        return true;
    }

    private static String headerLines(HttpURLConnection http) {
        StringBuilder lines = new StringBuilder();
        for (Map.Entry<String, List<String>> header : http.getHeaderFields().entrySet()) {
            // The status line has no name.
            if (header.getKey() == null) continue;
            lines.append(header.getKey()).append(": ")
                    .append(String.join(", ", header.getValue())).append('\n');
        }
        return lines.toString();
    }

    private static String text(byte[] utf8) {
        return new String(utf8, StandardCharsets.UTF_8);
    }
}
