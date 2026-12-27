// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.content.Context

/** Something that plays music: the watch itself or the phone. */
interface Deck {
  val now: Phone.Now

  /** 0 to 100, or null while unknown. */
  val volume: Int?

  /** What went wrong, or what it is busy with. */
  val problem: String?

  /** "toggle", "next", "previous", "favorite", "shuffle", "karaoke" (phone only) */
  fun press(context: Context, action: String)

  /** Louder or quieter by some steps. */
  fun turn(context: Context, by: Int)

  companion object {
    private var here: Boolean? = null

    /** Whether music is played by the watch, and not by the phone. */
    fun here(context: Context): Boolean = here ?: when {
      Player.now.playing -> true
      Phone.now.playing -> false
      else -> prefs(context).getBoolean("here", true)
    }

    fun choose(context: Context, watch: Boolean) {
      here = watch
      prefs(context).edit().putBoolean("here", watch).apply()
      Screens.changed()
    }

    fun current(context: Context): Deck = if (here(context)) Player else Phone

    private fun prefs(context: Context) = context.getSharedPreferences("deck", Context.MODE_PRIVATE)
  }
}
