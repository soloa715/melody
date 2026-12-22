// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.newpipe;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Map;

import org.schabi.newpipe.extractor.downloader.Downloader;
import org.schabi.newpipe.extractor.downloader.Request;
import org.schabi.newpipe.extractor.downloader.Response;
import org.schabi.newpipe.extractor.exceptions.ReCaptchaException;

/** The HTTP client NewPipeExtractor uses, built on the platform's HttpURLConnection. */
public final class HttpDownloader extends Downloader {
    /** A common desktop browser, which is what YouTube's web pages expect. */
    public static final String USER_AGENT =
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0";

    @Override
    public Response execute(final Request request) throws IOException, ReCaptchaException {
        final HttpURLConnection c = (HttpURLConnection) new URL(request.url()).openConnection();
        c.setConnectTimeout(20_000);
        c.setReadTimeout(30_000);
        c.setInstanceFollowRedirects(true);
        c.setRequestMethod(request.httpMethod());
        c.setRequestProperty("User-Agent", USER_AGENT);
        for (final Map.Entry<String, List<String>> h : request.headers().entrySet()) {
            c.setRequestProperty(h.getKey(), String.join(", ", h.getValue()));
        }
        final byte[] body = request.dataToSend();
        if (body != null) {
            c.setDoOutput(true);
            try (OutputStream out = c.getOutputStream()) {
                out.write(body);
            }
        }
        final int code = c.getResponseCode();
        if (code == 429) {
            c.disconnect();
            throw new ReCaptchaException("YouTube asked to slow down (reCaptcha)", request.url());
        }
        final InputStream in = code >= 400 ? c.getErrorStream() : c.getInputStream();
        String text = "";
        if (in != null) {
            try (InputStream s = in) {
                final ByteArrayOutputStream buf = new ByteArrayOutputStream();
                final byte[] chunk = new byte[16 * 1024];
                int n;
                while ((n = s.read(chunk)) != -1) {
                    buf.write(chunk, 0, n);
                }
                text = new String(buf.toByteArray(), StandardCharsets.UTF_8);
            }
        }
        // The status line comes back under a null key, which NewPipe can't look up.
        final Map<String, List<String>> headers = new java.util.HashMap<>();
        for (final Map.Entry<String, List<String>> h : c.getHeaderFields().entrySet()) {
            if (h.getKey() != null) {
                headers.put(h.getKey(), h.getValue());
            }
        }
        final Response r = new Response(code, c.getResponseMessage(), headers, text,
                c.getURL().toString());
        c.disconnect();
        return r;
    }
}
