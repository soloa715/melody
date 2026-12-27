// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle

/** Where Melody opens: what plays, search and the lists. */
class HomeActivity : ListScreen() {
  override fun onCreate(state: Bundle?) {
    super.onCreate(state)
    // For the player's and the downloads' notifications; both work without them.
    val asked = getPreferences(MODE_PRIVATE)
    if (Build.VERSION.SDK_INT >= 33 && !Phone.demo && !asked.getBoolean("asked", false) &&
      checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
    ) {
      asked.edit().putBoolean("asked", true).apply()
      requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 1)
    }
  }

  override fun title() = "Melody"

  override fun rows(): List<Row> {
    val out = mutableListOf<Row>()
    val here = Deck.here(this)
    val now = Deck.current(this).now
    if (now.title.isNotEmpty()) {
      out += Row(now.title, now.artist, if (now.playing) R.drawable.melody_note else R.drawable.melody_play, bright = true) {
        startActivity(Intent(this, PlayerActivity::class.java))
      }
    }
    if (here) {
      out += Row("Search", icon = R.drawable.melody_search) { SearchActivity.open(this) }
      val coming = Downloads.waiting.size
      out += Row(
        "Downloads",
        Downloads.problem ?: if (coming > 0) "$coming on the way" else count(Downloads.songs.size),
        R.drawable.melody_download,
      ) { SongsActivity.open(this, "downloads") }
      val favorites = Library.favorites()
      if (favorites.isNotEmpty()) {
        out += Row("Favorites", count(favorites.size), R.drawable.melody_heart) { SongsActivity.open(this, "favorites") }
      }
      if (Library.recent.isNotEmpty()) {
        out += Row("Recent", icon = R.drawable.melody_recent) { SongsActivity.open(this, "recent") }
      }
      for ((group, name) in listOf("playlists" to "Playlists", "mixes" to "Mixes")) {
        if (!Library.groups[group].isNullOrEmpty()) {
          out += Row(name, icon = R.drawable.melody_list) { SongsActivity.open(this, "group:$group") }
        }
      }
      if (Library.groups.values.all { it.isEmpty() }) {
        out += Row("Your playlists", "Open Melody on your phone once to bring them here")
      }
    } else {
      Phone.problem?.let { out += Row(it) }
      for (l in Phone.lists) out += Row(l.title, icon = R.drawable.melody_list) { SongsActivity.open(this, "phone:${l.id}") }
    }
    out += Row(
      if (here) "Playing on this watch" else "Playing on your phone", "Tap to change",
      if (here) R.drawable.melody_watch else R.drawable.melody_phone,
    ) { Deck.choose(this, !here) }
    return out
  }

  private fun count(n: Int) = if (n == 1) "1 song" else "$n songs"
}
