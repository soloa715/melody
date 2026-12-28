// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.net.Uri
import org.json.JSONArray
import org.json.JSONObject

/** A song the watch can play itself: it is on YouTube, or can be looked for there. */
data class Song(
  /** The address Melody on the phone knows it by: `youtube:<id>` or `find:…` */
  val uri: String,
  val title: String,
  val artist: String,
  /** Seconds, 0 when unknown. */
  val length: Int,
  val art: String?,
  /** Its YouTube video, when the phone already found it. */
  val video: String?,
) {
  val key get() = uri

  /** What a `find:` address says, which is cleaner than a title someone typed. */
  val wanted: Wanted by lazy {
    val q = if (uri.startsWith("find:")) Uri.parse("http://x/?" + uri.removePrefix("find:")) else null
    Wanted(
      q?.getQueryParameter("t") ?: title,
      q?.getQueryParameter("a") ?: artist,
      q?.getQueryParameter("d")?.toIntOrNull() ?: length,
    )
  }

  fun json() = JSONObject().put("u", uri).put("t", title).put("a", artist).put("d", length)
    .put("c", art).put("v", video)

  companion object {
    fun of(o: JSONObject) = Song(
      o.getString("u"), o.getString("t"), o.optString("a"), o.optInt("d"),
      o.optString("c").ifEmpty { null }, o.optString("v").ifEmpty { null },
    )
  }
}

/** A list of songs: a playlist, a mix, the favorites… */
class Playlist(val id: String, val title: String, val songs: List<Song>) {
  fun json() = JSONObject().put("id", id).put("title", title).put("songs", songs.json())
}

fun JSONArray.objects(): List<JSONObject> = (0 until length()).map { getJSONObject(it) }
fun JSONArray.songs(): List<Song> = objects().map(Song::of)
fun List<Song>.json() = JSONArray().also { a -> forEach { a.put(it.json()) } }
