// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.newpipe

import android.content.Context
import android.content.Intent
import com.google.android.gms.wearable.MessageEvent
import com.google.android.gms.wearable.WearableListenerService

/** Takes the presses on the watch. Android starts it for each of them, also with Melody closed. */
class WatchService : WearableListenerService() {
  private val simple = setOf("toggle", "next", "previous", "favorite", "shuffle", "karaoke")

  // Not on the main thread, so it may wait a moment.
  override fun onMessageReceived(event: MessageEvent) {
    if (event.path != "/melody/do") return
    val action = String(event.data)
    val node = event.sourceNodeId
    when {
      action == "hello" -> {
        Watch.lists(this)
        Watch.tell(this, node, "/melody/hello", "${PlaybackService.running}")
        Watch.tell(this, node, "/melody/volume", "${Watch.volume(this, 0)}")
        offer("watch")
      }
      // Hearts tapped on the watch. It sends them again until Melody has them.
      action.startsWith("likes:") -> offer(action)
      action.startsWith("volume:") -> {
        val steps = action.substringAfter(':').toIntOrNull()?.coerceIn(-20, 20) ?: return
        Watch.tell(this, node, "/melody/volume", "${Watch.volume(this, steps)}")
      }
      action in simple || action.startsWith("play:") -> {
        Actions.push(action)
        // Between two presses the app isn't listening for a moment either.
        Thread.sleep(500)
        if (Actions.stuck) open(applicationContext, node)
      }
    }
  }

  /** Something for Melody if it is open; no reason to open it. */
  private fun offer(action: String) {
    Actions.push(action)
    Thread.sleep(500)
    if (Actions.stuck) Actions.drop()
  }

  /** The music plays in the app, so it has to be open: opens it if Android allows that. */
  private fun open(context: Context, node: String) {
    if (!android.provider.Settings.canDrawOverlays(context)) {
      Actions.drop()
      return Watch.tell(context, node, "/melody/problem", "Open Melody on your phone first")
    }
    Watch.tell(context, node, "/melody/problem", "Opening Melody on your phone…")
    try {
      context.startActivity(
        context.packageManager.getLaunchIntentForPackage(context.packageName)!!
          .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      )
    } catch (e: Exception) {
      android.util.Log.w("Melody", "open for the watch: ${e.message}")
    }
    var tries = 0
    while (Actions.stuck && tries++ < 40) Thread.sleep(500)
    if (Actions.stuck) {
      Actions.drop()
      Watch.tell(context, node, "/melody/problem", "Melody didn't start. Open it on your phone")
    }
  }
}
