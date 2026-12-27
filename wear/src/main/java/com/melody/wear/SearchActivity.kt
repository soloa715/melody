// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.app.Activity
import android.app.RemoteInput
import android.content.ActivityNotFoundException
import android.content.Intent
import android.os.Bundle
import android.speech.RecognizerIntent

/** Songs from YouTube Music, asked for by voice or with the watch's keyboard. */
class SearchActivity : ListScreen() {
  private var query = ""
  private var found: List<Song>? = null
  private var trouble: String? = null

  override fun onCreate(state: Bundle?) {
    super.onCreate(state)
    query = state?.getString("query") ?: intent.getStringExtra("query").orEmpty()
    if (query.isEmpty()) ask() else search()
  }

  override fun onSaveInstanceState(state: Bundle) {
    super.onSaveInstanceState(state)
    state.putString("query", query)
  }

  override fun title() = query.ifEmpty { "Search" }

  override fun rows(): List<Row> {
    val again = Row("Search again", icon = R.drawable.melody_search) { ask() }
    val songs = found
    return when {
      query.isEmpty() -> listOf(again)
      trouble != null -> listOf(Row(trouble!!), again)
      songs == null -> listOf(Row("Searching…"))
      songs.isEmpty() -> listOf(Row("Nothing found"), again)
      // One song and then what goes well after it, not the other results.
      else -> songs.map { s -> SongsActivity.row(this, s) { SongsActivity.play(this, listOf(s), 0) } } + again
    }
  }

  private fun search() {
    found = null
    trouble = null
    show()
    val q = query
    Thread {
      val got = try {
        Result.success(YouTube.search(q))
      } catch (e: Exception) {
        android.util.Log.w("Melody", "search: ${e.message}")
        Result.failure(e)
      }
      runOnUiThread {
        if (q != query) return@runOnUiThread
        found = got.getOrNull()
        if (got.isFailure) trouble = if (Net.online(this)) "YouTube doesn't answer right now" else "No internet"
        show()
      }
    }.start()
  }

  /** Android's own screen for it: voice, keyboard or handwriting, whatever the watch has. */
  private fun ask() {
    val input = RemoteInput.Builder(TEXT).setLabel("Song or artist").build()
    try {
      startActivityForResult(
        Intent("android.support.wearable.input.action.REMOTE_INPUT")
          .putExtra("android.support.wearable.input.extra.REMOTE_INPUTS", arrayOf(input)),
        1,
      )
    } catch (e: ActivityNotFoundException) {
      try {
        startActivityForResult(
          Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_WEB_SEARCH),
          2,
        )
      } catch (e: ActivityNotFoundException) {
        query = " "
        trouble = "This watch has no keyboard"
        show()
      }
    }
  }

  @Deprecated("The way without extra libraries")
  override fun onActivityResult(code: Int, result: Int, data: Intent?) {
    val said = when {
      result != RESULT_OK || data == null -> null
      code == 1 -> RemoteInput.getResultsFromIntent(data)?.getCharSequence(TEXT)?.toString()
      else -> data.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS)?.firstOrNull()
    }
    if (!said.isNullOrBlank()) {
      query = said.trim()
      search()
    } else if (query.isEmpty()) {
      finish()
    }
  }

  companion object {
    private const val TEXT = "text"

    fun open(from: Activity) = from.startActivity(Intent(from, SearchActivity::class.java))
  }
}
