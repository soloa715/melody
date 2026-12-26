// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.newpipe;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

import org.json.JSONArray;
import org.json.JSONObject;

import org.schabi.newpipe.extractor.Image;
import org.schabi.newpipe.extractor.InfoItem;
import org.schabi.newpipe.extractor.ListExtractor;
import org.schabi.newpipe.extractor.NewPipe;
import org.schabi.newpipe.extractor.Page;
import org.schabi.newpipe.extractor.ServiceList;
import org.schabi.newpipe.extractor.StreamingService;
import org.schabi.newpipe.extractor.channel.ChannelInfo;
import org.schabi.newpipe.extractor.channel.tabs.ChannelTabInfo;
import org.schabi.newpipe.extractor.channel.tabs.ChannelTabs;
import org.schabi.newpipe.extractor.linkhandler.ListLinkHandler;
import org.schabi.newpipe.extractor.localization.ContentCountry;
import org.schabi.newpipe.extractor.localization.Localization;
import org.schabi.newpipe.extractor.playlist.PlaylistInfo;
import org.schabi.newpipe.extractor.search.SearchInfo;
import org.schabi.newpipe.extractor.services.youtube.YoutubeParsingHelper;
import org.schabi.newpipe.extractor.services.youtube.linkHandler.YoutubeSearchQueryHandlerFactory;
import org.schabi.newpipe.extractor.stream.AudioStream;
import org.schabi.newpipe.extractor.stream.DeliveryMethod;
import org.schabi.newpipe.extractor.stream.StreamInfo;
import org.schabi.newpipe.extractor.stream.StreamInfoItem;
import org.schabi.newpipe.extractor.stream.StreamType;

/**
 * Melody's YouTube/SoundCloud access on Android, through NewPipeExtractor.
 *
 * <p>Every answer is a JSON string shaped like yt-dlp's output (the fields Melody's Rust
 * side reads), so the rest of the app treats both the same way.</p>
 */
public final class Extract {
    private static volatile boolean ready;

    private Extract() {
    }

    public static synchronized void init() {
        if (ready) {
            return;
        }
        final Locale locale = Locale.getDefault();
        final String country = locale.getCountry().isEmpty() ? "US" : locale.getCountry();
        NewPipe.init(new HttpDownloader(),
                new Localization(locale.getLanguage().isEmpty() ? "en" : locale.getLanguage(),
                        country),
                new ContentCountry(country));
        ready = true;
    }

    // ---------- search, links ----------

    /** {@code site}: "music" (YouTube Music songs), "youtube" or "soundcloud". */
    public static String search(final String site, final String query) throws Exception {
        init();
        final StreamingService service;
        final List<String> filters = new ArrayList<>();
        if ("soundcloud".equals(site)) {
            service = ServiceList.SoundCloud;
            filters.add("tracks");
        } else {
            service = ServiceList.YouTube;
            filters.add("music".equals(site)
                    ? YoutubeSearchQueryHandlerFactory.MUSIC_SONGS
                    : YoutubeSearchQueryHandlerFactory.VIDEOS);
        }
        final SearchInfo info = SearchInfo.getInfo(service,
                service.getSearchQHFactory().fromQuery(query, filters, ""));
        final JSONArray entries = new JSONArray();
        final boolean music = "music".equals(site);
        for (final InfoItem item : info.getRelatedItems()) {
            if (item instanceof StreamInfoItem && entries.length() < 30) {
                entries.put(entry((StreamInfoItem) item, service, music));
            }
        }
        return playlist(entries);
    }

    /** The songs behind a link: one song, a playlist, a mix or a channel. */
    public static String open(final String url, final int max) throws Exception {
        init();
        final StreamingService service = NewPipe.getServiceByUrl(url);
        final JSONArray entries = new JSONArray();
        switch (service.getLinkTypeByUrl(url)) {
            case STREAM:
                return single(StreamInfo.getInfo(service, url));
            case PLAYLIST: {
                final PlaylistInfo info = PlaylistInfo.getInfo(service, url);
                addAll(entries, info.getRelatedItems(), service, max);
                Page next = info.getNextPage();
                while (entries.length() < max && Page.isValid(next)) {
                    final ListExtractor.InfoItemsPage<StreamInfoItem> page =
                            PlaylistInfo.getMoreItems(service, url, next);
                    addAll(entries, page.getItems(), service, max);
                    next = page.getNextPage();
                }
                break;
            }
            case CHANNEL: {
                final ChannelInfo channel = ChannelInfo.getInfo(service, url);
                ListLinkHandler tab = null;
                for (final ListLinkHandler t : channel.getTabs()) {
                    final List<String> f = t.getContentFilters();
                    if (f.contains(ChannelTabs.VIDEOS) || f.contains(ChannelTabs.TRACKS)) {
                        tab = t;
                        break;
                    }
                }
                if (tab == null && !channel.getTabs().isEmpty()) {
                    tab = channel.getTabs().get(0);
                }
                if (tab != null) {
                    final ChannelTabInfo info = ChannelTabInfo.getInfo(service, tab);
                    for (final InfoItem item : info.getRelatedItems()) {
                        if (item instanceof StreamInfoItem && entries.length() < max) {
                            entries.put(entry((StreamInfoItem) item, service, false));
                        }
                    }
                }
                break;
            }
            default:
                throw new IllegalArgumentException("Melody can't open that link");
        }
        return playlist(entries);
    }

    // ---------- playing ----------

    /**
     * Where a song's audio is: yt-dlp's "-J -f bestaudio" answer, trimmed to what
     * Melody reads. {@code low} asks for a small file, for mobile data.
     */
    public static String resolve(final String url, final boolean low) throws Exception {
        init();
        final StreamInfo info = StreamInfo.getInfo(NewPipe.getServiceByUrl(url), url);
        AudioStream best = null;
        for (final AudioStream a : info.getAudioStreams()) {
            if (!a.isUrl() || a.getDeliveryMethod() != DeliveryMethod.PROGRESSIVE_HTTP) {
                continue;
            }
            if (best == null || score(a, low) > score(best, low)) {
                best = a;
            }
        }
        if (best == null) {
            throw new IllegalStateException("No playable audio for this song");
        }
        final String audio = best.getContent();
        final JSONObject headers = new JSONObject();
        if (YoutubeParsingHelper.isVisionOsStreamingUrl(audio)) {
            headers.put("User-Agent", YoutubeParsingHelper.getVisionOsUserAgent(null));
        } else {
            headers.put("User-Agent", HttpDownloader.USER_AGENT);
            if (audio.contains("googlevideo.com")) {
                headers.put("Origin", "https://www.youtube.com");
                headers.put("Referer", "https://www.youtube.com/");
            }
        }
        final String ext = best.getFormat() == null ? "bin" : best.getFormat().getSuffix();
        final JSONObject v = new JSONObject();
        v.put("url", audio);
        v.put("protocol", "https");
        v.put("ext", "opus".equals(ext) ? "ogg" : ext);
        v.put("format_id", String.valueOf(best.getId()));
        v.put("duration", info.getStreamType() == StreamType.LIVE_STREAM ? 0 : info.getDuration());
        v.put("http_headers", headers);
        return v.toString();
    }

    /** Higher is better: plain AAC first (plays everywhere), then bitrate. */
    private static int score(final AudioStream a, final boolean low) {
        final String ext = a.getFormat() == null ? "" : a.getFormat().getSuffix();
        final int kind = "m4a".equals(ext) ? 2 : ("webm".equals(ext) || "mp3".equals(ext)) ? 1 : 0;
        // Original-language audio first, not a dubbed track.
        final boolean dubbed = a.getAudioTrackType() != null
                && a.getAudioTrackType().name().contains("DUBBED");
        if (low && a.getAverageBitrate() > 0) {
            // About 64 kbit/s: half the data, and still fine to listen to.
            return (dubbed ? 0 : 100_000_000) - Math.abs(a.getAverageBitrate() - 64) * 10 + kind;
        }
        return (dubbed ? 0 : 100_000_000) + kind * 10_000_000 + Math.max(0, a.getAverageBitrate());
    }

    // ---------- shapes ----------

    private static void addAll(final JSONArray out, final List<StreamInfoItem> items,
                               final StreamingService service, final int max) throws org.json.JSONException {
        for (final StreamInfoItem item : items) {
            if (out.length() >= max) {
                return;
            }
            out.put(entry(item, service, false));
        }
    }

    private static String key(final StreamingService service) {
        return service == ServiceList.SoundCloud ? "Soundcloud" : "Youtube";
    }

    private static JSONObject entry(final StreamInfoItem item, final StreamingService service,
                                    final boolean music) throws org.json.JSONException {
        final JSONObject e = new JSONObject();
        final String url = item.getUrl();
        e.put("ie_key", key(service));
        e.put("url", url);
        e.put("webpage_url", url);
        e.put("title", item.getName());
        final String id = idOf(url);
        if (id != null) {
            e.put("id", id);
        }
        if (item.getUploaderName() != null) {
            e.put("channel", item.getUploaderName());
            // A YouTube Music song's "uploader" is its artist.
            if (music) {
                e.put("artist", item.getUploaderName());
            }
        }
        if (item.getDuration() > 0) {
            e.put("duration", item.getDuration());
        }
        if (item.getStreamType() == StreamType.LIVE_STREAM
                || item.getStreamType() == StreamType.AUDIO_LIVE_STREAM) {
            e.put("live_status", "is_live");
        }
        final String thumb = bestImage(item.getThumbnails());
        if (thumb != null) {
            e.put("thumbnail", thumb);
        }
        return e;
    }

    private static String single(final StreamInfo info) throws org.json.JSONException {
        final JSONObject e = new JSONObject();
        e.put("ie_key", key(info.getService()));
        e.put("url", info.getUrl());
        e.put("webpage_url", info.getUrl());
        e.put("title", info.getName());
        final String id = idOf(info.getUrl());
        if (id != null) {
            e.put("id", id);
        }
        e.put("channel", info.getUploaderName());
        e.put("duration", info.getDuration());
        if (info.getStreamType() == StreamType.LIVE_STREAM
                || info.getStreamType() == StreamType.AUDIO_LIVE_STREAM) {
            e.put("live_status", "is_live");
        }
        final String thumb = bestImage(info.getThumbnails());
        if (thumb != null) {
            e.put("thumbnail", thumb);
        }
        return e.toString();
    }

    private static String playlist(final JSONArray entries) throws org.json.JSONException {
        final JSONObject v = new JSONObject();
        v.put("_type", "playlist");
        v.put("entries", entries);
        return v.toString();
    }

    private static String bestImage(final List<Image> images) {
        String best = null;
        int height = -1;
        for (final Image i : images) {
            if (i.getHeight() > height || best == null) {
                best = i.getUrl();
                height = i.getHeight();
            }
        }
        return best;
    }

    /** The 11-character id of a YouTube video link, if it is one. */
    static String idOf(final String url) {
        if (url == null) {
            return null;
        }
        final java.util.regex.Matcher m = java.util.regex.Pattern
                .compile("(?:v=|youtu\\.be/|/shorts/|/embed/)([A-Za-z0-9_-]{11})")
                .matcher(url);
        return m.find() ? m.group(1) : null;
    }
}
