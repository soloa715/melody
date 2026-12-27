// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Shader
import android.os.Bundle

/**
 * Shows the screens with made-up songs. `--es screen` opens one: player, output, search
 * (with `--es query`), the id of a list, or play, find and keep, which play and download.
 */
class DemoActivity : Activity() {
  override fun onCreate(state: Bundle?) {
    super.onCreate(state)
    val cover = Bitmap.createBitmap(300, 300, Bitmap.Config.ARGB_8888)
    Canvas(cover).drawPaint(Paint().apply {
      shader = LinearGradient(0f, 0f, 300f, 300f, 0xFFE0508A.toInt(), 0xFF3040C0.toInt(), Shader.TileMode.CLAMP)
    })
    Phone.demo = true
    Phone.now = Phone.Now(
      title = "A rather long song title that has to scroll", artist = "عمرو دياب", playing = true,
      favorite = true, shuffle = true, duration = 200_000, position = 70_000,
      at = System.currentTimeMillis(), cover = cover,
    )
    Phone.lists = Phone.parse(
      """[{"id":"mixes","title":"Mixes","items":[{"id":"mix:1","title":"On repeat","subtitle":"25 songs"}]},
      {"id":"playlists","title":"Playlists","items":[{"id":"playlist:1","title":"Road trip","subtitle":"40 songs"}]},
      {"id":"favorites","title":"Favorites","items":[]},{"id":"recent","title":"Recent","items":[]}]"""
    )
    Library.open(this)
    Library.save(
      """{"mixes":[],"playlists":[{"id":"playlist:1","title":"Road trip","songs":[
      {"u":"find:t=Hello&a=Adele&d=295","t":"Hello","a":"Adele","d":295},
      {"u":"youtube:dQw4w9WgXcQ","t":"Never Gonna Give You Up","a":"Rick Astley","d":213}]}],
      "favorites":[{"u":"youtube:dQw4w9WgXcQ","t":"Never Gonna Give You Up","a":"Rick Astley","d":213}]}"""
    )
    intent.getStringExtra("speaker")?.let { Player.speaker = true }
    Deck.choose(this, intent.getStringExtra("on") != "phone")
    // To hear a file without YouTube: it is put where a finished song would be.
    intent.getStringExtra("file")?.let {
      val to = java.io.File(cacheDir, "songs/dQw4w9WgXcQ")
      to.parentFile?.mkdirs()
      java.io.File(it).copyTo(to, true)
    }
    when (val screen = intent.getStringExtra("screen")) {
      "player" -> startActivity(Intent(this, PlayerActivity::class.java))
      "output" -> startActivity(Intent(this, OutputActivity::class.java))
      "search" -> startActivity(
        Intent(this, SearchActivity::class.java).putExtra("query", intent.getStringExtra("query"))
      )
      "play" -> SongsActivity.play(this, Library.favorites(), 0)
      "find" -> SongsActivity.play(this, Library.list("playlist:1")!!.songs, 0)
      "keep" -> Library.list("playlist:1")!!.let {
        Downloads.follow(it, true)
        SongsActivity.open(this, "downloads")
      }
      null -> startActivity(Intent(this, HomeActivity::class.java))
      else -> SongsActivity.open(this, screen)
    }
    finish()
  }
}
