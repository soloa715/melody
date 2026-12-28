// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.content.Context
import com.melody.newpipe.Extract
import org.json.JSONObject

/** Searching and finding the audio on YouTube, on the watch itself. All of it takes a while. */
object YouTube {
  class Audio(val url: String, val headers: Map<String, String>)

  /** Songs on YouTube Music. */
  fun search(query: String): List<Song> = entries(Extract.search("music", query))

  /** Songs that go well after this one. */
  fun radio(video: String): List<Song> =
    entries(Extract.open("https://www.youtube.com/watch?v=$video&list=RD$video", 25))
      .filter { it.uri != "youtube:$video" && it.length in 30..900 }

  fun audio(video: String): Audio {
    val v = JSONObject(Extract.resolve(link(video), false))
    val h = v.getJSONObject("http_headers")
    return Audio(v.getString("url"), h.keys().asSequence().associateWith { h.getString(it) })
  }

  /** The video to play for a song. Matches are kept, so each is looked for once. */
  fun video(context: Context, song: Song): String {
    if (song.uri.startsWith("youtube:")) return song.uri.removePrefix("youtube:")
    val known = context.getSharedPreferences("matches", Context.MODE_PRIVATE)
    known.getString(song.uri, null)?.let { return it }
    song.video?.let { return it }
    val w = song.wanted
    val seen = mutableListOf<Found>()
    for (site in listOf("music", "youtube")) for (q in Match.queries(w)) {
      val found = entries(Extract.search(site, q)).map {
        Found(it.uri.removePrefix("youtube:"), it.title, it.artist, it.length)
      }
      Match.best(w, found).firstOrNull()?.let { return keep(context, song, it.video) }
      seen += found
    }
    return Match.best(w, seen, any = true).firstOrNull()?.let { keep(context, song, it.video) }
      ?: throw Exception("Couldn't find this song")
  }

  private fun keep(context: Context, song: Song, video: String): String {
    context.getSharedPreferences("matches", Context.MODE_PRIVATE).edit().putString(song.uri, video).apply()
    return video
  }

  private fun link(video: String) = "https://www.youtube.com/watch?v=$video"

  private fun entries(json: String): List<Song> =
    JSONObject(json).optJSONArray("entries")?.objects().orEmpty().mapNotNull { e ->
      val id = e.optString("id").ifEmpty { return@mapNotNull null }
      if (e.optString("live_status") == "is_live") return@mapNotNull null
      val artist = e.optString("artist").ifEmpty { e.optString("channel") }.removeSuffix(" - Topic")
      Song("youtube:$id", e.optString("title"), artist, e.optInt("duration"), e.optString("thumbnail").ifEmpty { null }, id)
    }
}
