// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Handler
import android.os.Looper
import com.google.android.gms.tasks.Tasks
import com.google.android.gms.wearable.DataClient
import com.google.android.gms.wearable.DataItem
import com.google.android.gms.wearable.DataMapItem
import com.google.android.gms.wearable.MessageClient
import com.google.android.gms.wearable.Wearable
import java.util.concurrent.Executors
import java.util.zip.GZIPInputStream
import org.json.JSONArray

/**
 * Melody on the phone, as the watch knows it: what plays there and the lists to pick from.
 * Presses go to the phone, where the music plays. The other half is Watch.kt and
 * WatchService.kt in src-tauri/plugins/newpipe.
 */
object Phone : Deck {
  data class Now(
    val title: String = "",
    val artist: String = "",
    val playing: Boolean = false,
    val favorite: Boolean = false,
    val shuffle: Boolean = false,
    val karaoke: Boolean = false,
    val duration: Long = 0,
    val position: Long = 0,
    /** When the phone said so, on the clock that watch and phone share. */
    val at: Long = 0,
    val cover: Bitmap? = null,
  ) {
    fun positionNow(): Long {
      val on = if (playing) (System.currentTimeMillis() - at).coerceAtLeast(0) else 0
      return if (duration > 0) (position + on).coerceIn(0, duration) else 0
    }
  }

  class Entry(val id: String, val title: String, val subtitle: String)
  class Songs(val id: String, val title: String, val items: List<Entry>)

  override var now = Now()
  var lists: List<Songs> = emptyList()

  /** The phone's volume, 0 to 100, or null while unknown. */
  override var volume: Int? = null
  override var problem: String? = null

  /** Shows made-up songs, without a phone (only the debug build turns it on). */
  var demo = false

  /** What the phone said last. `now` runs ahead of it when a button was pressed. */
  private var said = Now()

  private val main = Handler(Looper.getMainLooper())
  private val work = Executors.newSingleThreadExecutor()
  private var answered = false
  private var steps = 0

  private var data: DataClient.OnDataChangedListener? = null
  private var messages: MessageClient.OnMessageReceivedListener? = null

  private var watching = 0

  /** Listens to the phone while a screen shows. */
  fun watch(context: Context) {
    watching++
    if (demo || watching > 1) return
    val app = context.applicationContext
    data = DataClient.OnDataChangedListener { events ->
      // The events are only good inside this call.
      events.filter { it.type == com.google.android.gms.wearable.DataEvent.TYPE_CHANGED }
        .map { it.dataItem.freeze() }
        .forEach { take(app, it) }
    }.also { Wearable.getDataClient(app).addListener(it) }
    messages = MessageClient.OnMessageReceivedListener { e ->
      hear(e.path, String(e.data))
    }.also { Wearable.getMessageClient(app).addListener(it) }
    // What the phone said before this app was opened.
    Wearable.getDataClient(app).getDataItems(Uri.parse("wear://*/melody"), DataClient.FILTER_PREFIX)
      .addOnSuccessListener { items ->
        items.map { it.freeze() }.forEach { take(app, it) }
        items.release()
      }
    answered = false
    send(app, "hello")
    main.postDelayed(silence, 6000)
  }

  fun unwatch(context: Context) {
    watching--
    if (demo || watching > 0) return
    val app = context.applicationContext
    main.removeCallbacks(silence)
    data?.let { Wearable.getDataClient(app).removeListener(it) }
    messages?.let { Wearable.getMessageClient(app).removeListener(it) }
    data = null
    messages = null
  }

  private val silence = Runnable {
    if (!answered && problem == null) failed("Melody on your phone doesn't answer. Is it the newest version?")
  }

  private fun changed() = Screens.changed()

  /** The press didn't work: says why, and shows what the phone said last. */
  private fun failed(why: String) {
    problem = why
    now = said.copy(playing = false, position = said.positionNow())
    changed()
  }

  /** A message from the phone, on the main thread. */
  private fun hear(path: String, text: String) {
    when (path) {
      "/melody/hello" -> {
        answered = true
        problem = null
        Library.tellPhone()
        // Melody was closed since it last said what plays.
        if (text == "false" && now.playing) now = now.copy(playing = false, position = now.positionNow())
      }
      "/melody/volume" -> volume = text.toIntOrNull()
      "/melody/problem" -> return failed(text)
    }
    changed()
  }

  /** Reads what the phone left. Covers and lists come as files, so not on the main thread. */
  private fun take(app: Context, item: DataItem) = work.execute {
    try {
      val map = DataMapItem.fromDataItem(item).dataMap
      fun bytes(key: String) = map.getAsset(key)?.let { asset ->
        Tasks.await(Wearable.getDataClient(app).getFdForAsset(asset)).inputStream?.use { it.readBytes() }
      }
      when (item.uri.path) {
        "/melody/now" -> {
          val cover = bytes("cover")?.let { BitmapFactory.decodeByteArray(it, 0, it.size) }
          val heard = Now(
            map.getString("title", ""), map.getString("artist", ""), map.getBoolean("playing"),
            map.getBoolean("favorite"), map.getBoolean("shuffle"), map.getBoolean("karaoke"),
            map.getLong("duration"), map.getLong("position"), map.getLong("at"), cover,
          )
          main.post {
            if (heard.at < said.at) return@post
            said = heard
            now = heard
            if (heard.playing) problem = null
            changed()
          }
        }
        "/melody/library" -> {
          val zipped = bytes("json") ?: return@execute
          val json = GZIPInputStream(zipped.inputStream()).use { String(it.readBytes()) }
          main.post { Library.save(json) }
        }
        "/melody/lists" -> {
          val read = parse(String(bytes("json") ?: return@execute))
          main.post {
            lists = read
            changed()
          }
        }
      }
    } catch (e: Exception) {
      android.util.Log.w("Melody", "from the phone: ${e.message}")
    }
  }

  fun parse(json: String): List<Songs> = JSONArray(json).objects().map { s ->
    Songs(s.getString("id"), s.getString("title"), s.getJSONArray("items").objects().map {
      Entry(it.getString("id"), it.getString("title"), it.optString("subtitle"))
    })
  }

  /** Presses a button of the player, and shows the result before the phone answers. */
  override fun press(context: Context, action: String) {
    problem = null
    now = when (action) {
      "toggle" -> now.copy(
        playing = !now.playing, position = now.positionNow(), at = System.currentTimeMillis()
      )
      "favorite" -> now.copy(favorite = !now.favorite)
      "shuffle" -> now.copy(shuffle = !now.shuffle)
      "karaoke" -> now.copy(karaoke = !now.karaoke)
      else -> now
    }
    changed()
    send(context, action)
  }

  /** Turns the phone's music up or down. A turn of the crown is many steps: sends them together. */
  override fun turn(context: Context, by: Int) {
    val app = context.applicationContext
    if (steps == 0) main.postDelayed({
      val all = steps
      steps = 0
      if (all != 0) send(app, "volume:$all")
    }, 120)
    steps += by
  }

  /** `quiet` when nobody pressed anything, so there is nothing to complain about. */
  fun send(context: Context, action: String, quiet: Boolean = false) {
    if (demo) return
    val app = context.applicationContext
    work.execute {
      try {
        val phone = Tasks.await(Wearable.getNodeClient(app).connectedNodes)
          .let { nodes -> nodes.firstOrNull { it.isNearby } ?: nodes.firstOrNull() }
        if (phone == null) {
          if (!quiet) main.post { failed("Your phone isn't connected") }
          return@execute
        }
        Tasks.await(Wearable.getMessageClient(app).sendMessage(phone.id, "/melody/do", action.toByteArray()))
      } catch (e: Exception) {
        android.util.Log.w("Melody", "to the phone: ${e.message}")
        if (!quiet) main.post { failed("Couldn't reach your phone") }
      }
    }
  }
}
