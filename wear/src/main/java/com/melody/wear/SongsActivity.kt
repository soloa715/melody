// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.app.Activity
import android.content.Intent
import org.json.JSONObject

/**
 * What's in a list: songs, the lists of a group ("group:playlists"), a list of the phone
 * ("phone:mixes"), or what can be done with a song ("song", after holding it).
 */
class SongsActivity : ListScreen() {
  private val id by lazy { intent.getStringExtra("id")!! }
  private val held by lazy { Song.of(JSONObject(intent.getStringExtra("song")!!)) }
  private val what get() = id.substringAfter(':')

  override fun title() = when {
    id == "song" -> held.title
    id.startsWith("group:") -> if (what == "mixes") "Mixes" else "Playlists"
    id.startsWith("phone:") -> Phone.lists.find { it.id == what }?.title ?: "Your phone"
    else -> Library.list(id)?.title ?: "Melody"
  }

  override fun rows(): List<Row> = when {
    id == "song" -> menu(held)
    id.startsWith("group:") -> Library.groups[what].orEmpty().map { p ->
      Row(p.title, if (Downloads.follows(p.id)) "Downloaded" else "${p.songs.size} songs") { open(this, p.id) }
    }
    id.startsWith("phone:") -> Phone.lists.find { it.id == what }?.items.orEmpty().map {
      Row(it.title, it.subtitle) {
        Phone.press(this, "play:${it.id}")
        startActivity(Intent(this, PlayerActivity::class.java))
      }
    }
    else -> Library.list(id)?.let(::songs) ?: emptyList()
  }.ifEmpty { listOf(Row("Nothing here yet")) }

  private fun songs(list: Playlist): List<Row> {
    val out = mutableListOf<Row>()
    if (id == "downloads") {
      Downloads.problem?.let { out += Row(it, "Tap to try again") { Downloads.add(emptyList()) } }
      Downloads.now?.let { (song, part) -> out += Row(song.title, "${(part * 100).toInt()} %", R.drawable.melody_download) }
      val left = Downloads.waiting.size
      if (left > 0) out += Row("Stop downloading", "$left on the way", R.drawable.melody_minus) { Downloads.stop() }
    }
    if (list.songs.size > 1) {
      out += Row("Shuffle", icon = R.drawable.melody_shuffle) { play(list.songs, 0, true) }
    }
    if (id != "downloads" && id != "recent" && list.songs.isNotEmpty()) {
      val on = Downloads.follows(list.id)
      val left = list.songs.count { !Downloads.has(it) }
      out += Row(
        if (on) "Remove downloads" else "Download",
        when {
          on && left > 0 -> "$left on the way"
          on -> "All songs are on the watch"
          else -> "$left songs"
        },
        if (on) R.drawable.melody_done else R.drawable.melody_download,
      ) { Downloads.follow(list, !on) }
    }
    list.songs.forEachIndexed { i, s -> out += row(this, s) { play(list.songs, i) } }
    return out
  }

  private fun play(songs: List<Song>, at: Int, shuffle: Boolean = false) = play(this, songs, at, shuffle)

  private fun menu(s: Song): List<Row> {
    fun done(then: () -> Unit): () -> Unit = {
      then()
      finish()
    }
    val kept = Downloads.has(s) || Downloads.coming(s)
    val liked = Library.liked(s)
    return listOf(
      Row("Play next", icon = R.drawable.melody_next, tap = done {
        if (Player.song == null) play(this, listOf(s), 0) else Player.playNext(listOf(s))
      }),
      Row(
        if (kept) "Remove download" else "Download", icon = if (kept) R.drawable.melody_done else R.drawable.melody_download,
        tap = done { if (kept) Downloads.remove(s) else Downloads.add(listOf(s)) },
      ),
      Row(
        if (liked) "Remove from favorites" else "Add to favorites",
        icon = if (liked) R.drawable.melody_heart else R.drawable.melody_heart_empty,
        tap = done { Library.like(s, !liked) },
      ),
    )
  }

  companion object {
    fun open(from: Activity, id: String, song: Song? = null) = from.startActivity(
      Intent(from, SongsActivity::class.java).putExtra("id", id).putExtra("song", song?.json()?.toString())
    )

    fun row(from: Activity, s: Song, tap: () -> Unit) = Row(
      s.title, s.artist, if (Downloads.has(s)) R.drawable.melody_done else 0,
      hold = { open(from, "song", s) }, tap = tap,
    )

    fun play(from: Activity, songs: List<Song>, at: Int, shuffle: Boolean = false) {
      Deck.choose(from, true)
      from.startActivity(Intent(from, PlayerActivity::class.java))
      Player.play(from, songs, at, shuffle)
    }
  }
}
