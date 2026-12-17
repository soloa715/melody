// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.newpipe

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.IBinder

/**
 * Keeps Melody alive while music plays in the background, with a media notification and
 * lock-screen/headset controls. Playback itself stays in the app's web view; this only
 * passes button presses back to it.
 */
class PlaybackService : Service() {
  companion object {
    const val UPDATE = "com.melody.UPDATE"
    const val STOP = "com.melody.STOP"
    private const val PRESS = "com.melody.PRESS"
    private const val CHANNEL = "playback"
    private const val ID = 1

    @Volatile
    var running = false
  }

  private var session: MediaSession? = null
  private var title = ""
  private var artist = ""
  private var playing = false

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onCreate() {
    super.onCreate()
    running = true
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      val ch = NotificationChannel(CHANNEL, "Playback", NotificationManager.IMPORTANCE_LOW)
      ch.setShowBadge(false)
      getSystemService(NotificationManager::class.java).createNotificationChannel(ch)
    }
    session = MediaSession(this, "Melody").apply {
      setCallback(object : MediaSession.Callback() {
        override fun onPlay() = Actions.push("toggle")
        override fun onPause() = Actions.push("toggle")
        override fun onSkipToNext() = Actions.push("next")
        override fun onSkipToPrevious() = Actions.push("previous")
        override fun onStop() = Actions.push("stop")
      })
      isActive = true
    }
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    when (intent?.action) {
      STOP -> {
        stopForegroundCompat(true)
        stopSelf()
        return START_NOT_STICKY
      }
      PRESS -> intent.getStringExtra("action")?.let { Actions.push(it) }
      UPDATE -> {
        title = intent.getStringExtra("title") ?: ""
        artist = intent.getStringExtra("artist") ?: ""
        playing = intent.getBooleanExtra("playing", false)
      }
    }
    show()
    return START_NOT_STICKY
  }

  private fun show() {
    val state = PlaybackState.Builder()
      .setActions(
        PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or
          PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_SKIP_TO_NEXT or
          PlaybackState.ACTION_SKIP_TO_PREVIOUS or PlaybackState.ACTION_STOP
      )
      .setState(
        if (playing) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED,
        PlaybackState.PLAYBACK_POSITION_UNKNOWN,
        1f
      )
      .build()
    session?.setPlaybackState(state)
    session?.setMetadata(
      android.media.MediaMetadata.Builder()
        .putString(android.media.MediaMetadata.METADATA_KEY_TITLE, title)
        .putString(android.media.MediaMetadata.METADATA_KEY_ARTIST, artist)
        .build()
    )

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

  private fun button(icon: Int, label: String, action: String, code: Int): Notification.Action {
    val i = Intent(this, PlaybackService::class.java).setAction(PRESS).putExtra("action", action)
    val pi = PendingIntent.getService(
      this, code, i, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
    )
    @Suppress("DEPRECATION")
    return Notification.Action.Builder(icon, label, pi).build()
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
    session?.release()
    session = null
    super.onDestroy()
  }
}
