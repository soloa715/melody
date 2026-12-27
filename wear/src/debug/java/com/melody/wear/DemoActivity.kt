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

/** Shows the screens with made-up songs. `--es screen lists` opens the lists. */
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
    val screen = if (intent.getStringExtra("screen") == "lists") ListsActivity::class.java
      else PlayerActivity::class.java
    startActivity(Intent(this, screen))
    finish()
  }
}
