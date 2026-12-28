// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.content.Intent
import android.provider.Settings

/** Asks where the music should come out when no headphones are connected. */
class OutputActivity : ListScreen() {
  private var looking = false

  override fun title() = "Listen on"

  override fun rows(): List<Row> {
    val out = mutableListOf(
      Row("Headphones", "Connect them by Bluetooth", R.drawable.melody_headphones) {
        looking = true
        startActivity(
          Intent(Settings.ACTION_BLUETOOTH_SETTINGS)
            .putExtra("EXTRA_CONNECTION_ONLY", true)
            .putExtra("EXTRA_CLOSE_ON_CONNECT", true)
            // Only things that play sound.
            .putExtra("android.bluetooth.devicepicker.extra.FILTER_TYPE", 1)
        )
      }
    )
    if (Player.hasSpeaker(this)) {
      out += Row("This watch", "Its own speaker", R.drawable.melody_watch) {
        Player.speaker = true
        go()
      }
    }
    out += Row("Your phone", "Play there instead", R.drawable.melody_phone) {
      Deck.choose(this, false)
      finish()
    }
    return out
  }

  override fun onResume() {
    super.onResume()
    if (looking && Player.headphones(this)) go()
  }

  private fun go() {
    PlayerService.send(this, "play")
    finish()
  }
}
