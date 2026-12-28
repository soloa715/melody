// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.media.AudioDeviceInfo
import android.media.AudioManager
import java.io.File
import org.json.JSONObject

/** The watch's own player, as the screens see it: the queue and what plays. PlayerService plays. */
object Player : Deck {
  override var now = Phone.Now()
  override var problem: String? = null

  var queue: List<Song> = emptyList()
    private set
  var index = -1
    private set
  private var shuffled = false

  /** The queue in its own order, while shuffled. */
  private var ordered: List<Song> = emptyList()

  /** Someone agreed to play through the watch's speaker, until headphones were used. */
  var speaker = false

  val song: Song? get() = queue.getOrNull(index)
  val next: Song? get() = queue.getOrNull(index + 1)

  private lateinit var app: Context
  private var ready = false
  private val file get() = File(app.filesDir, "queue.json")

  fun open(context: Context) {
    if (ready) return
    ready = true
    app = context.applicationContext
    if (!file.exists()) return
    try {
      val o = JSONObject(file.readText())
      queue = o.getJSONArray("queue").songs()
      ordered = o.getJSONArray("ordered").songs()
      index = o.getInt("index")
      shuffled = o.getBoolean("shuffled")
      show(position = o.getLong("position"))
    } catch (e: Exception) {
      android.util.Log.w("Melody", "queue: ${e.message}")
    }
  }

  fun save() {
    if (!ready) return
    file.writeText(
      JSONObject().put("queue", queue.json()).put("ordered", ordered.json()).put("index", index)
        .put("shuffled", shuffled).put("position", now.positionNow()).toString()
    )
  }

  /** Updates what the screens show about the current song. */
  fun show(
    playing: Boolean = now.playing, position: Long = now.positionNow(), length: Long? = null, cover: Bitmap? = now.cover,
  ) {
    val s = song
    now = if (s == null) Phone.Now() else Phone.Now(
      s.title, s.artist, playing, Library.liked(s), shuffled, false,
      length ?: if (s.title == now.title && now.duration > 0) now.duration else s.length * 1000L,
      position, System.currentTimeMillis(), cover,
    )
    Screens.changed()
  }

  /** Plays these songs from one of them on, or in any order. */
  fun play(context: Context, songs: List<Song>, at: Int, shuffle: Boolean = false) {
    if (songs.isEmpty()) return
    open(context)
    ordered = songs
    shuffled = shuffle
    val first = if (shuffle) songs.indices.random() else at.coerceIn(songs.indices)
    queue = if (shuffle) listOf(songs[first]) + (songs - songs[first]).shuffled() else songs
    index = if (shuffle) 0 else first
    start(context)
  }

  fun playNext(songs: List<Song>) {
    queue = queue.take(index + 1) + songs + queue.drop(index + 1)
    ordered = ordered + songs
    save()
  }

  /** More songs once the queue ends. */
  fun append(songs: List<Song>) {
    val there = queue.map { it.key }.toSet()
    queue = queue + songs.filter { it.key !in there }
    ordered = ordered + songs.filter { it.key !in there }
  }

  /** Goes to another song of the queue; false when there is none. */
  fun move(by: Int): Boolean {
    if (index + by !in queue.indices) return false
    index += by
    return true
  }

  private fun start(context: Context) {
    show(playing = false, position = 0, length = 0, cover = null)
    save()
    problem = null
    PlayerService.send(context, "start")
    if (!mayPlay(context)) askOutput(context)
  }

  override fun press(context: Context, action: String) {
    open(context)
    val s = song ?: return
    problem = null
    when (action) {
      "favorite" -> {
        Library.like(s, !Library.liked(s))
        show()
      }
      "shuffle" -> {
        shuffled = !shuffled
        if (shuffled) {
          queue = queue.take(index + 1) + queue.drop(index + 1).shuffled()
        } else {
          queue = ordered
          index = ordered.indexOfFirst { it.key == s.key }.coerceAtLeast(0)
        }
        show()
        save()
      }
      else -> PlayerService.send(context, action)
    }
  }

  // ---------- volume and where the sound goes ----------

  private fun audio(context: Context) = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager

  override var volume: Int? = null

  fun hearVolume(context: Context) {
    val a = audio(context)
    volume = a.getStreamVolume(AudioManager.STREAM_MUSIC) * 100 /
      a.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(1)
  }

  override fun turn(context: Context, by: Int) {
    val a = audio(context)
    val stream = AudioManager.STREAM_MUSIC
    val to = (a.getStreamVolume(stream) + by).coerceIn(0, a.getStreamMaxVolume(stream))
    try {
      a.setStreamVolume(stream, to, 0)
    } catch (e: SecurityException) {
      // Do Not Disturb can forbid it.
    }
    hearVolume(context)
    Screens.changed()
  }

  /** Numbers of AudioDeviceInfo: Bluetooth music, hearing aids, plugs, and the LE Audio kinds. */
  private val HEADPHONES = setOf(
    AudioDeviceInfo.TYPE_BLUETOOTH_A2DP, AudioDeviceInfo.TYPE_WIRED_HEADPHONES, AudioDeviceInfo.TYPE_WIRED_HEADSET,
    AudioDeviceInfo.TYPE_USB_HEADSET, AudioDeviceInfo.TYPE_HEARING_AID, 26, 27, 30,
  )

  private fun outputs(context: Context) =
    audio(context).getDevices(AudioManager.GET_DEVICES_OUTPUTS).map { it.type }

  fun headphones(context: Context) = outputs(context).any { it in HEADPHONES }

  fun hasSpeaker(context: Context) = AudioDeviceInfo.TYPE_BUILTIN_SPEAKER in outputs(context) &&
    context.packageManager.hasSystemFeature(PackageManager.FEATURE_AUDIO_OUTPUT)

  /** Android wants no music from a watch's speaker unless someone asked for it. */
  fun mayPlay(context: Context) = headphones(context) || speaker

  /** Asks where to play, when no headphones are connected. */
  fun askOutput(context: Context) =
    context.startActivity(Intent(context, OutputActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
}
