// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.newpipe

import android.content.Context
import android.graphics.Bitmap
import android.media.AudioManager
import com.google.android.gms.wearable.Asset
import com.google.android.gms.wearable.PutDataMapRequest
import com.google.android.gms.wearable.Wearable
import java.io.ByteArrayOutputStream
import java.util.zip.GZIPOutputStream

/**
 * Tells the watch app (wear/) what plays and which lists there are. Google Play services
 * keeps both on the watch, so they show at once when the app opens there. The names here
 * are the same as in wear/src/main/java/com/melody/wear/Phone.kt.
 */
object Watch {
  data class Now(
    val title: String,
    val artist: String,
    val playing: Boolean,
    val favorite: Boolean,
    val shuffle: Boolean,
    val karaoke: Boolean,
    val duration: Long,
    val position: Long,
  )

  private var last: Now? = null
  private var lastAt = 0L
  private var cover: Bitmap? = null
  private var coverBytes: ByteArray? = null

  /** Sends what plays, unless the watch can already tell (the song just went on). */
  @Synchronized
  fun now(context: Context, now: Now, art: Bitmap?) {
    val at = System.currentTimeMillis()
    val before = last
    if (before != null && art === cover && now.copy(position = 0) == before.copy(position = 0)) {
      val expected = before.position + if (before.playing) at - lastAt else 0
      if (Math.abs(now.position - expected) < 2000) return
    }
    if (art !== cover) coverBytes = art?.let(::small)
    cover = art
    last = now
    lastAt = at
    put(context, "/melody/now") {
      putString("title", now.title)
      putString("artist", now.artist)
      putBoolean("playing", now.playing)
      putBoolean("favorite", now.favorite)
      putBoolean("shuffle", now.shuffle)
      putBoolean("karaoke", now.karaoke)
      putLong("duration", now.duration)
      putLong("position", now.position)
      putLong("at", at)
      coverBytes?.let { putAsset("cover", Asset.createFromBytes(it)) }
    }
  }

  /** The mixes, playlists and songs to pick from. */
  fun lists(context: Context) {
    val json = CarLibrary.saved(context) ?: return
    put(context, "/melody/lists") { putAsset("json", Asset.createFromBytes(json)) }
  }

  /** The songs of the playlists, mixes and favorites, which the watch plays by itself. */
  fun library(context: Context, json: String) {
    val zipped = ByteArrayOutputStream()
    GZIPOutputStream(zipped).use { it.write(json.toByteArray()) }
    put(context, "/melody/library") { putAsset("json", Asset.createFromBytes(zipped.toByteArray())) }
  }

  /** Phones without Google Play services have no watch either, so failing is fine. */
  private fun put(context: Context, path: String, fill: com.google.android.gms.wearable.DataMap.() -> Unit) {
    try {
      val request = PutDataMapRequest.create(path)
      request.dataMap.fill()
      Wearable.getDataClient(context.applicationContext)
        .putDataItem(request.asPutDataRequest().setUrgent())
        .addOnFailureListener { android.util.Log.i("Melody", "watch: ${it.message}") }
    } catch (e: Exception) {
      android.util.Log.i("Melody", "watch: ${e.message}")
    }
  }

  /** Answers the watch that sent something. */
  fun tell(context: Context, node: String, path: String, text: String) {
    Wearable.getMessageClient(context.applicationContext).sendMessage(node, path, text.toByteArray())
  }

  /** Turns the music up or down by some steps; answers the volume from 0 to 100. */
  fun volume(context: Context, steps: Int): Int {
    val audio = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    val music = AudioManager.STREAM_MUSIC
    val max = audio.getStreamMaxVolume(music).coerceAtLeast(1)
    val old = audio.getStreamVolume(music)
    val new = (old + steps).coerceIn(0, max)
    try {
      if (new != old) audio.setStreamVolume(music, new, 0)
    } catch (e: SecurityException) {
      // Do Not Disturb can forbid it.
    }
    return audio.getStreamVolume(music) * 100 / max
  }

  private fun small(b: Bitmap): ByteArray {
    val side = 360
    val f = side.toFloat() / maxOf(b.width, b.height, side)
    val s = Bitmap.createScaledBitmap(
      b, (b.width * f).toInt().coerceAtLeast(1), (b.height * f).toInt().coerceAtLeast(1), true
    )
    return ByteArrayOutputStream().also { s.compress(Bitmap.CompressFormat.JPEG, 80, it) }.toByteArray()
  }
}
