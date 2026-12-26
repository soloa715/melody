// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.newpipe

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.view.View
import android.widget.RemoteViews
import java.io.File

/** The home screen widget: the song, its cover and buttons. */
class PlayerWidget : AppWidgetProvider() {
  override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = draw(context)

  companion object {
    private const val PREFS = "melody-widget"
    private const val COVER = "widget-cover.jpg"

    /** Remembers the song, so the widget still shows it after Melody was closed. */
    fun show(context: Context, title: String, artist: String, playing: Boolean) {
      context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
        .putString("title", title)
        .putString("artist", artist)
        .putBoolean("playing", playing)
        .apply()
      draw(context)
    }

    fun saveCover(context: Context, cover: Bitmap?) {
      val file = File(context.filesDir, COVER)
      try {
        if (cover == null) {
          file.delete()
        } else {
          val side = 192
          val small = Bitmap.createScaledBitmap(cover, side, side * cover.height / cover.width, true)
          file.outputStream().use { small.compress(Bitmap.CompressFormat.JPEG, 85, it) }
        }
      } catch (e: Exception) {
        android.util.Log.w("Melody", "widget cover: ${e.message}")
      }
    }

    private fun draw(context: Context) {
      val manager = AppWidgetManager.getInstance(context) ?: return
      val me = ComponentName(context, PlayerWidget::class.java)
      if (manager.getAppWidgetIds(me).isEmpty()) return
      val saved = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
      val live = PlaybackService.running
      val playing = live && saved.getBoolean("playing", false)
      val artist = saved.getString("artist", "") ?: ""
      val v = RemoteViews(context.packageName, R.layout.melody_widget)
      v.setTextViewText(R.id.melody_title, saved.getString("title", "").orEmpty().ifEmpty { "Melody" })
      v.setTextViewText(R.id.melody_artist, artist)
      v.setViewVisibility(R.id.melody_artist, if (artist.isEmpty()) View.GONE else View.VISIBLE)
      v.setImageViewResource(
        R.id.melody_toggle, if (playing) R.drawable.melody_pause else R.drawable.melody_play
      )
      val cover = BitmapFactory.decodeFile(File(context.filesDir, COVER).path)
      if (cover != null) v.setImageViewBitmap(R.id.melody_cover, cover)
      else v.setImageViewResource(R.id.melody_cover, context.applicationInfo.icon)

      val open = openApp(context, null, 10)
      v.setOnClickPendingIntent(R.id.melody_cover, open)
      v.setOnClickPendingIntent(R.id.melody_text, open)
      for ((view, action, code) in listOf(
        Triple(R.id.melody_previous, "previous", 1),
        Triple(R.id.melody_toggle, "toggle", 2),
        Triple(R.id.melody_next, "next", 3),
      )) {
        // A closed Melody has to open first, and starts playing then.
        val press = if (live) PlaybackService.press(context, action, code)
          else openApp(context, if (action == "toggle") "toggle" else null, 10 + code)
        v.setOnClickPendingIntent(view, press)
      }
      manager.updateAppWidget(me, v)
    }

    private fun openApp(context: Context, action: String?, code: Int): PendingIntent? {
      val i = context.packageManager.getLaunchIntentForPackage(context.packageName) ?: return null
      if (action != null) i.putExtra(Actions.EXTRA, action)
      return PendingIntent.getActivity(
        context, code, i, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
      )
    }
  }
}
