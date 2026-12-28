// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.content.Context
import android.os.Handler
import android.os.Looper
import java.io.File
import org.json.JSONArray
import org.json.JSONObject

/** What changes tell the screens; always on the main thread. */
object Screens {
  private val main = Handler(Looper.getMainLooper())
  private val open = mutableSetOf<() -> Unit>()
  private val run = Runnable { open.toList().forEach { it() } }

  fun add(changed: () -> Unit) {
    open += changed
  }

  fun remove(changed: () -> Unit) {
    open -= changed
  }

  /** Several changes in a row draw the screens once. */
  fun changed() {
    main.removeCallbacks(run)
    main.post(run)
  }
}

/**
 * The songs the watch knows without the phone: the lists the phone sent last, what was
 * liked and played here. Kept in files.
 */
object Library {
  class Like(val song: Song, val on: Boolean)

  /** "mixes" and "playlists", each with lists of songs. */
  var groups: Map<String, List<Playlist>> = emptyMap()
    private set
  private var favorites: List<Song> = emptyList()

  /** Hearts tapped here that the phone hasn't got yet. */
  private var likes: Map<String, Like> = emptyMap()
  var recent: List<Song> = emptyList()
    private set
  private lateinit var app: Context
  private var ready = false

  fun open(context: Context) {
    if (ready) return
    ready = true
    app = context.applicationContext
    read("library.json")?.let(::take)
    read("mine.json")?.let { text ->
      val o = JSONObject(text)
      recent = o.getJSONArray("recent").songs()
      likes = o.getJSONArray("likes").objects().map { Like(Song.of(it), it.getBoolean("on")) }
        .associateBy { it.song.key }
    }
    Downloads.open(app)
  }

  private fun read(name: String) = File(app.filesDir, name).takeIf { it.exists() }?.let {
    try {
      it.readText()
    } catch (e: Exception) {
      null
    }
  }

  /** The phone's library arrived. */
  fun save(json: String) {
    take(json)
    File(app.filesDir, "library.json").writeText(json)
    // What the phone now says as well needn't be remembered.
    val theirs = favorites.map { it.key }.toSet()
    val left = likes.filter { (key, like) -> like.on != (key in theirs) }
    if (left.size != likes.size) {
      likes = left
      saveMine()
    }
    Downloads.follow()
    Screens.changed()
  }

  private fun take(json: String) {
    val o = JSONObject(json)
    fun lists(key: String) = o.optJSONArray(key)?.objects().orEmpty()
      .map { Playlist(it.getString("id"), it.getString("title"), it.getJSONArray("songs").songs()) }
    groups = mapOf("mixes" to lists("mixes"), "playlists" to lists("playlists"))
    favorites = o.optJSONArray("favorites")?.songs().orEmpty()
  }

  private fun saveMine() = File(app.filesDir, "mine.json").writeText(
    JSONObject().put("recent", recent.json()).put("likes", likesJson()).toString()
  )

  private fun likesJson() =
    JSONArray().also { a -> likes.values.forEach { a.put(it.song.json().put("on", it.on)) } }

  fun favorites(): List<Song> =
    likes.values.filter { it.on }.map { it.song }.reversed() + favorites.filter { it.key !in likes }

  fun liked(song: Song) = likes[song.key]?.on ?: favorites.any { it.key == song.key }

  fun like(song: Song, on: Boolean) {
    likes = likes - song.key + (song.key to Like(song, on))
    saveMine()
    tellPhone()
    Screens.changed()
  }

  /** Hands the hearts to the phone; it answers by sending a library that has them. */
  fun tellPhone() {
    if (likes.isNotEmpty()) Phone.send(app, "likes:${likesJson()}", quiet = true)
  }

  fun played(song: Song) {
    recent = (listOf(song) + recent.filter { it.key != song.key }).take(50)
    saveMine()
  }

  fun list(id: String): Playlist? = when (id) {
    "favorites" -> Playlist(id, "Favorites", favorites())
    "downloads" -> Playlist(id, "Downloads", Downloads.songs)
    "recent" -> Playlist(id, "Recent", recent)
    else -> groups.values.flatten().find { it.id == id }
  }
}
