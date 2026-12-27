// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.newpipe

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.browse.MediaBrowser
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.Bundle
import android.service.media.MediaBrowserService

/**
 * Keeps Melody alive while music plays in the background, with a media notification and
 * lock-screen/headset controls. Playback itself stays in the app's web view; this only
 * passes button presses back to it. Android Auto browses and controls Melody through it
 * too.
 */
class PlaybackService : MediaBrowserService() {
  companion object {
    const val UPDATE = "com.melody.UPDATE"
    const val STOP = "com.melody.STOP"
    private const val PRESS = "com.melody.PRESS"
    private const val CHANNEL = "playback"
    private const val ID = 1
    private const val CONTROLS = PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or
      PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_SKIP_TO_NEXT or
      PlaybackState.ACTION_SKIP_TO_PREVIOUS or PlaybackState.ACTION_STOP or
      PlaybackState.ACTION_SEEK_TO or PlaybackState.ACTION_PLAY_FROM_MEDIA_ID or
      PlaybackState.ACTION_PLAY_FROM_SEARCH

    /** Started, so not only looked at by a car. */
    @Volatile
    var running = false
    private var current: PlaybackService? = null

    fun press(context: Context, action: String, code: Int): PendingIntent = PendingIntent.getService(
      context,
      code,
      Intent(context, PlaybackService::class.java).setAction(PRESS).putExtra("action", action),
      PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
    )

    fun libraryChanged() {
      val s = current ?: return
      s.notifyChildrenChanged(CarLibrary.ROOT)
      for (list in CarLibrary.children(s, CarLibrary.ROOT)) list.mediaId?.let { s.notifyChildrenChanged(it) }
    }
  }

  private var session: MediaSession? = null
  private var wifi: android.net.wifi.WifiManager.WifiLock? = null
  private val main by lazy { android.os.Handler(mainLooper) }
  private var favorite = false
  private var shuffle = false
  private var karaoke = false
  private var title = ""
  private var artist = ""
  private var playing = false
  private var duration = 0L
  private var position = 0L
  private var artUrl: String? = null
  private var art: android.graphics.Bitmap? = null

  override fun onGetRoot(client: String, uid: Int, hints: Bundle?): BrowserRoot? =
    if (CarLibrary.allows(this, client, uid)) BrowserRoot(CarLibrary.ROOT, null) else null

  override fun onLoadChildren(parent: String, result: Result<MutableList<MediaBrowser.MediaItem>>) =
    result.sendResult(CarLibrary.children(this, parent))

  override fun onCreate() {
    super.onCreate()
    current = this
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      val ch = NotificationChannel(CHANNEL, "Playback", NotificationManager.IMPORTANCE_LOW)
      ch.setShowBadge(false)
      getSystemService(NotificationManager::class.java).createNotificationChannel(ch)
    }
    session = MediaSession(this, "Melody").apply {
      setCallback(object : MediaSession.Callback() {
        override fun onPlay() = ask("toggle")
        override fun onPause() = Actions.push("toggle")
        override fun onSkipToNext() = Actions.push("next")
        override fun onSkipToPrevious() = Actions.push("previous")
        override fun onStop() = Actions.push("stop")
        override fun onSeekTo(pos: Long) = Actions.push("seek:$pos")
        override fun onCustomAction(action: String, extras: Bundle?) = Actions.push(action)
        override fun onPlayFromMediaId(id: String?, extras: Bundle?) = ask("play:$id")
        override fun onPlayFromSearch(query: String?, extras: Bundle?) =
          if (query.isNullOrBlank()) ask("toggle") else ask("search:$query")
      })
      isActive = true
    }
    sessionToken = session?.sessionToken
    // Not sent to the watch: only looked at by a car, or the first update comes next.
    showState(tellWatch = false)
  }

  /** The music plays in the app, so it has to be open: opens it if it isn't. */
  private fun ask(action: String) {
    Actions.push(action)
    if (!Actions.stuck) return
    // Between two presses the app isn't listening for a moment either.
    main.postDelayed({ if (Actions.stuck) openApp() }, 500)
  }

  private fun openApp() {
    // Android only lets an app that may show over others open from the background.
    if (!android.provider.Settings.canDrawOverlays(this)) {
      return cantOpen("Allow \"Start from the car\" in Melody's settings while parked, or open Melody first")
    }
    session?.setPlaybackState(
      PlaybackState.Builder()
        .setActions(CONTROLS)
        .setState(PlaybackState.STATE_CONNECTING, 0, 0f)
        .build()
    )
    try {
      startActivity(
        packageManager.getLaunchIntentForPackage(packageName)!!.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      )
    } catch (e: Exception) {
      android.util.Log.w("Melody", "open for the car: ${e.message}")
    }
    main.postDelayed({
      if (Actions.stuck) cantOpen("Melody didn't start. Open it on your phone once you are parked")
    }, 20_000)
  }

  private fun cantOpen(why: String) {
    session?.setPlaybackState(
      PlaybackState.Builder()
        .setActions(CONTROLS)
        .setState(PlaybackState.STATE_ERROR, 0, 0f)
        .setErrorMessage(why)
        .build()
    )
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    when (intent?.action) {
      STOP -> {
        running = false
        playing = false
        showState()
        PlayerWidget.show(this, title, artist, false)
        keepWifi(false)
        stopForegroundCompat(true)
        stopSelf()
        return START_NOT_STICKY
      }
      PRESS -> {
        intent.getStringExtra("action")?.let { Actions.push(it) }
        // A press left over from before Melody was closed: there's nothing to show.
        if (!running) {
          stopSelf()
          return START_NOT_STICKY
        }
      }
      UPDATE -> {
        running = true
        title = intent.getStringExtra("title") ?: ""
        artist = intent.getStringExtra("artist") ?: ""
        playing = intent.getBooleanExtra("playing", false)
        favorite = intent.getBooleanExtra("favorite", false)
        shuffle = intent.getBooleanExtra("shuffle", false)
        karaoke = intent.getBooleanExtra("karaoke", false)
        duration = intent.getLongExtra("duration", 0L)
        position = intent.getLongExtra("position", 0L)
        val url = intent.getStringExtra("art")
        if (url != artUrl) {
          artUrl = url
          art = null
          if (url != null) loadArt(url) else PlayerWidget.saveCover(this, null)
        }
      }
    }
    show()
    keepWifi(playing)
    return START_NOT_STICKY
  }

  /** Keeps Wi-Fi awake while music plays, so songs load and other devices can control it. */
  private fun keepWifi(on: Boolean) {
    try {
      if (on && wifi == null) {
        val m = applicationContext.getSystemService(WIFI_SERVICE) as android.net.wifi.WifiManager
        @Suppress("DEPRECATION")
        wifi = m.createWifiLock(android.net.wifi.WifiManager.WIFI_MODE_FULL_HIGH_PERF, "melody:playback")
          .apply {
            setReferenceCounted(false)
            acquire()
          }
      } else if (!on) {
        wifi?.release()
        wifi = null
      }
    } catch (e: Exception) {
      android.util.Log.w("Melody", "Wi-Fi lock: ${e.message}")
    }
  }

  private fun showState(tellWatch: Boolean = true) {
    val state = PlaybackState.Builder()
      .setActions(CONTROLS)
      .setState(
        if (playing) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED,
        position,
        if (playing) 1f else 0f
      )
      .addCustomAction(
        "favorite",
        if (favorite) "Remove from favorites" else "Add to favorites",
        if (favorite) R.drawable.melody_heart else R.drawable.melody_heart_empty,
      )
      .addCustomAction(
        "karaoke",
        if (karaoke) "Karaoke off" else "Karaoke: turn the singer down",
        if (karaoke) R.drawable.melody_mic_on else R.drawable.melody_mic,
      )
      .addCustomAction(
        "shuffle",
        if (shuffle) "Shuffle off" else "Shuffle on",
        if (shuffle) R.drawable.melody_shuffle_on else R.drawable.melody_shuffle,
      )
      .build()
    session?.setPlaybackState(state)
    session?.setMetadata(
      android.media.MediaMetadata.Builder()
        .putString(android.media.MediaMetadata.METADATA_KEY_TITLE, title)
        .putString(android.media.MediaMetadata.METADATA_KEY_ARTIST, artist)
        .putLong(android.media.MediaMetadata.METADATA_KEY_DURATION, duration)
        .putBitmap(android.media.MediaMetadata.METADATA_KEY_ALBUM_ART, art)
        .build()
    )
    if (!tellWatch) return
    val now = Watch.Now(title, artist, playing, favorite, shuffle, karaoke, duration, position)
    Watch.now(this, now, art)
  }

  private fun show() {
    showState()
    PlayerWidget.show(this, title, artist, playing)
    val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      Notification.Builder(this, CHANNEL)
    } else {
      @Suppress("DEPRECATION") Notification.Builder(this)
    }
    val open = packageManager.getLaunchIntentForPackage(packageName)?.let {
      PendingIntent.getActivity(this, 0, it, PendingIntent.FLAG_IMMUTABLE)
    }
    val n = builder
      .setSmallIcon(applicationInfo.icon)
      .setContentTitle(title.ifEmpty { "Melody" })
      .setContentText(artist)
      .setLargeIcon(art)
      .setContentIntent(open)
      .setOngoing(playing)
      .setVisibility(Notification.VISIBILITY_PUBLIC)
      .addAction(button(android.R.drawable.ic_media_previous, "Previous", "previous", 1))
      .addAction(
        if (playing) button(android.R.drawable.ic_media_pause, "Pause", "toggle", 2)
        else button(android.R.drawable.ic_media_play, "Play", "toggle", 2)
      )
      .addAction(button(android.R.drawable.ic_media_next, "Next", "next", 3))
      .setStyle(
        Notification.MediaStyle()
          .setMediaSession(session?.sessionToken)
          .setShowActionsInCompactView(0, 1, 2)
      )
      .build()

    try {
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        startForeground(ID, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
      } else {
        startForeground(ID, n)
      }
      // Paused: let the person swipe the notification away.
      if (!playing) stopForegroundCompat(false)
    } catch (e: Exception) {
      // Android can refuse foreground mode from the background; still show the controls.
      getSystemService(NotificationManager::class.java).notify(ID, n)
    }
  }

  /** Fetches the cover (from the web or Melody's local server), then shows it. */
  private fun loadArt(url: String) {
    Thread {
      val bmp = try {
        val c = java.net.URL(url).openConnection() as java.net.HttpURLConnection
        c.connectTimeout = 10_000
        c.readTimeout = 15_000
        c.inputStream.use { android.graphics.BitmapFactory.decodeStream(it) }
      } catch (e: Exception) {
        null
      }
      if (url == artUrl) PlayerWidget.saveCover(this, bmp)
      if (bmp != null) {
        android.os.Handler(mainLooper).post {
          if (url == artUrl) {
            art = scaled(bmp)
            show()
          }
        }
      }
    }.start()
  }

  /** Notifications don't need a huge bitmap; keeps memory and IPC small. */
  private fun scaled(b: android.graphics.Bitmap): android.graphics.Bitmap {
    val max = 512
    if (b.width <= max && b.height <= max) return b
    val f = max.toFloat() / maxOf(b.width, b.height)
    return android.graphics.Bitmap.createScaledBitmap(
      b, (b.width * f).toInt(), (b.height * f).toInt(), true
    )
  }

  private fun button(icon: Int, label: String, action: String, code: Int): Notification.Action {
    @Suppress("DEPRECATION")
    return Notification.Action.Builder(icon, label, press(this, action, code)).build()
  }

  private fun stopForegroundCompat(remove: Boolean) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
      stopForeground(if (remove) STOP_FOREGROUND_REMOVE else STOP_FOREGROUND_DETACH)
    } else {
      @Suppress("DEPRECATION") stopForeground(remove)
    }
  }

  override fun onDestroy() {
    running = false
    main.removeCallbacksAndMessages(null)
    if (current === this) current = null
    keepWifi(false)
    PlayerWidget.show(this, title, artist, false)
    if (playing) {
      playing = false
      showState()
    }
    session?.release()
    session = null
    super.onDestroy()
  }
}
