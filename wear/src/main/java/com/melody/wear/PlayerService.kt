// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.media.AudioAttributes
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.MediaPlayer
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import java.util.concurrent.Executors

/** Plays Player's queue on the watch, also with the screen off. */
class PlayerService : Service() {
  companion object {
    private const val CHANNEL = "player"

    /** Actions: start, toggle, play, next, previous */
    fun send(context: Context, action: String) {
      context.startForegroundService(Intent(context, PlayerService::class.java).setAction(action))
    }
  }

  private val main = Handler(Looper.getMainLooper())
  private val work = Executors.newFixedThreadPool(4)
  private val audio by lazy { getSystemService(Context.AUDIO_SERVICE) as AudioManager }
  private lateinit var session: MediaSession
  private var player: MediaPlayer? = null
  private var prepared = false

  /** Goes up with each song, so that late answers for an older one are dropped. */
  private var turn = 0
  private var failed = 0

  /** Whether it should play once it can. */
  private var wanted = false
  private var paused = false
  private val sleep = Runnable { stopSelf() }

  private val attributes = AudioAttributes.Builder()
    .setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build()
  private val focus by lazy {
    AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN).setAudioAttributes(attributes)
      .setOnAudioFocusChangeListener({ change ->
        when (change) {
          AudioManager.AUDIOFOCUS_LOSS -> pause()
          AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> if (wanted) {
            pause()
            paused = true
          }
          AudioManager.AUDIOFOCUS_GAIN -> if (paused) play()
        }
      }, main).build()
  }

  private val unplugged = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
      if (!Player.speaker) pause()
    }
  }
  private val devices = object : AudioDeviceCallback() {
    override fun onAudioDevicesRemoved(removed: Array<out AudioDeviceInfo>) {
      if (wanted && !Player.mayPlay(this@PlayerService)) pause()
    }

    override fun onAudioDevicesAdded(added: Array<out AudioDeviceInfo>) {
      // The speaker was for when there was nothing else.
      if (Player.headphones(this@PlayerService)) Player.speaker = false
    }
  }

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onCreate() {
    super.onCreate()
    Library.open(this)
    Player.open(this)
    (getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager)
      .createNotificationChannel(NotificationChannel(CHANNEL, "Playing", NotificationManager.IMPORTANCE_LOW))
    session = MediaSession(this, "Melody").apply {
      setCallback(object : MediaSession.Callback() {
        override fun onPlay() = play()
        override fun onPause() = pause()
        override fun onStop() = pause()
        override fun onSkipToNext() = next()
        override fun onSkipToPrevious() = previous()
        override fun onSeekTo(pos: Long) = seek(pos)
      })
      setSessionActivity(openApp())
      isActive = true
    }
    registerReceiver(unplugged, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY))
    audio.registerAudioDeviceCallback(devices, main)
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    // Android wants this right after the start.
    notice()
    when (intent?.action) {
      "start" -> load(0, Player.mayPlay(this))
      "play" -> play()
      "toggle" -> if (wanted) pause() else play()
      "next" -> next()
      "previous" -> previous()
    }
    return START_NOT_STICKY
  }

  // ---------- one song ----------

  private fun load(from: Long, start: Boolean) {
    val song = Player.song ?: return stopSelf()
    val mine = ++turn
    drop()
    wanted = start
    main.removeCallbacks(sleep)
    Player.problem = if (Downloads.has(song)) null else "Finding the song…"
    Player.show(playing = false, position = from, length = song.length * 1000L, cover = null)
    showState()
    work.execute {
      try {
        val video = Downloads.video(song) ?: YouTube.video(this, song)
        val file = Files.of(this, video)
        main.post {
          if (mine != turn) return@post
          Files.only(this, setOfNotNull(video, Downloads.busy))
          prepare(mine, song, file, from)
        }
      } catch (e: Exception) {
        main.post { if (mine == turn) trouble(e) }
      }
    }
    work.execute {
      val cover = Covers.get(this, song) ?: return@execute
      main.post {
        if (mine != turn) return@post
        Player.show(cover = cover)
        showState()
      }
    }
  }

  private fun prepare(mine: Int, song: Song, file: SongFile, from: Long) {
    val p = MediaPlayer()
    player = p
    try {
      p.setAudioAttributes(attributes)
      p.setWakeMode(this, PowerManager.PARTIAL_WAKE_LOCK)
      p.setOnPreparedListener {
        if (mine != turn) return@setOnPreparedListener
        prepared = true
        failed = 0
        Player.problem = null
        Library.played(song)
        if (from > 0) p.seekTo(from, MediaPlayer.SEEK_CLOSEST)
        Player.show(position = from, length = p.duration.toLong().takeIf { it > 0 })
        if (wanted) play() else showState()
        ahead(mine, file)
      }
      p.setOnCompletionListener { if (mine == turn) next() }
      p.setOnErrorListener { _, what, extra ->
        if (mine == turn) trouble(file.trouble ?: Exception("player $what/$extra"))
        true
      }
      p.setDataSource(file.source())
      p.prepareAsync()
    } catch (e: Exception) {
      trouble(e)
    }
  }

  /** Gets the next song ready once this one is here, so that it starts at once. */
  private fun ahead(mine: Int, file: SongFile) = work.execute {
    try {
      file.await { if (mine != turn) throw InterruptedException() }
      if (Player.next == null) Player.song?.let { s ->
        val more = YouTube.radio(YouTube.video(this, s))
        main.post { if (mine == turn) Player.append(more) }
      }
      val next = Player.next ?: return@execute
      if (Downloads.has(next) || mine != turn) return@execute
      Files.of(this, YouTube.video(this, next))
    } catch (e: Exception) {
      android.util.Log.i("Melody", "next song: ${e.message}")
    }
  }

  private fun trouble(e: Exception) {
    android.util.Log.w("Melody", "can't play ${Player.song?.title}: ${e.message}")
    val song = Player.song?.title
    if (!Net.online(this)) return give("No internet. Downloads still play")
    if (++failed >= 3 || !wanted || !Player.move(1)) return give("Couldn't play \"$song\"")
    load(0, true)
  }

  private fun give(why: String) {
    failed = 0
    drop()
    wanted = false
    Player.problem = why
    Player.show(playing = false)
    showState()
    main.postDelayed(sleep, 60_000)
  }

  private fun drop() {
    prepared = false
    player?.release()
    player = null
  }

  // ---------- buttons ----------

  private fun play() {
    main.removeCallbacks(sleep)
    if (!Player.mayPlay(this)) {
      pause()
      return Player.askOutput(this)
    }
    val p = player
    if (p == null) return load(Player.now.positionNow(), true)
    wanted = true
    paused = false
    if (!prepared) return
    if (audio.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) return pause()
    p.start()
    Player.problem = null
    Player.show(playing = true, position = p.currentPosition.toLong())
    showState()
  }

  private fun pause() {
    wanted = false
    paused = false
    val p = player
    if (p != null && prepared) {
      if (p.isPlaying) p.pause()
      Player.show(playing = false, position = p.currentPosition.toLong())
    } else {
      Player.show(playing = false)
    }
    Player.save()
    showState()
    // Not forever: a sleeping player costs battery.
    main.removeCallbacks(sleep)
    main.postDelayed(sleep, 10 * 60_000L)
  }

  private fun next() {
    val keep = wanted
    if (Player.move(1)) return load(0, keep)
    drop()
    Player.show(playing = false, position = 0)
    pause()
  }

  private fun previous() {
    val p = player
    val keep = wanted
    if (p != null && prepared && p.currentPosition > 4000 || !Player.move(-1)) seek(0) else load(0, keep)
  }

  private fun seek(to: Long) {
    val p = player
    if (p == null || !prepared) return
    p.seekTo(to, MediaPlayer.SEEK_CLOSEST)
    Player.show(position = to)
    showState()
  }

  // ---------- what Android shows ----------

  private fun showState() {
    val now = Player.now
    val state = when {
      now.playing -> PlaybackState.STATE_PLAYING
      wanted -> PlaybackState.STATE_BUFFERING
      else -> PlaybackState.STATE_PAUSED
    }
    session.setPlaybackState(
      PlaybackState.Builder()
        .setActions(
          PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_PLAY_PAUSE or
            PlaybackState.ACTION_SKIP_TO_NEXT or PlaybackState.ACTION_SKIP_TO_PREVIOUS or
            PlaybackState.ACTION_SEEK_TO or PlaybackState.ACTION_STOP
        )
        .setState(state, now.positionNow(), if (now.playing) 1f else 0f)
        .build()
    )
    session.setMetadata(
      MediaMetadata.Builder()
        .putString(MediaMetadata.METADATA_KEY_TITLE, now.title)
        .putString(MediaMetadata.METADATA_KEY_ARTIST, now.artist)
        .putLong(MediaMetadata.METADATA_KEY_DURATION, now.duration)
        .putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, now.cover)
        .build()
    )
    notice()
    // Paused: Android may clear it away.
    if (!wanted) stopForeground(STOP_FOREGROUND_DETACH)
  }

  private fun openApp() = PendingIntent.getActivity(
    this, 0, Intent(this, PlayerActivity::class.java), PendingIntent.FLAG_IMMUTABLE
  )

  private fun notice() {
    val now = Player.now
    val n = Notification.Builder(this, CHANNEL)
      .setSmallIcon(R.drawable.melody_note)
      .setContentTitle(now.title.ifEmpty { "Melody" })
      .setContentText(now.artist)
      .setLargeIcon(now.cover)
      .setContentIntent(openApp())
      .setCategory(Notification.CATEGORY_TRANSPORT)
      .setOngoing(wanted)
      .setStyle(Notification.MediaStyle().setMediaSession(session.sessionToken))
      .build()
    try {
      if (Build.VERSION.SDK_INT >= 29) startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
      else startForeground(1, n)
    } catch (e: Exception) {
      android.util.Log.w("Melody", "notification: ${e.message}")
    }
  }

  override fun onDestroy() {
    turn++
    main.removeCallbacksAndMessages(null)
    Player.show(playing = false)
    Player.save()
    drop()
    Files.only(this, setOfNotNull(Downloads.busy))
    audio.abandonAudioFocusRequest(focus)
    audio.unregisterAudioDeviceCallback(devices)
    unregisterReceiver(unplugged)
    session.release()
    stopForeground(STOP_FOREGROUND_REMOVE)
    work.shutdown()
    super.onDestroy()
  }
}
