// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.view.View

/** How far the song is, along the edge of the screen. */
class Ring(context: Context) : View(context) {
  /** 0 to 1 */
  var part = 0f
    set(value) {
      field = value
      invalidate()
    }

  private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
    style = Paint.Style.STROKE
    strokeCap = Paint.Cap.ROUND
    strokeWidth = context.dp(4).toFloat()
  }

  override fun onDraw(c: Canvas) {
    val edge = context.dp(4).toFloat()
    val right = width - edge
    val bottom = height - edge
    paint.color = 0x40FFFFFF
    if (!resources.configuration.isScreenRound) {
      // A square watch gets a line at the top.
      val left = edge * 4
      val line = width - edge * 4
      c.drawLine(left, edge, line, edge, paint)
      paint.color = ACCENT
      if (part > 0) c.drawLine(left, edge, left + (line - left) * part, edge, paint)
      return
    }
    c.drawArc(edge, edge, right, bottom, 0f, 360f, false, paint)
    paint.color = ACCENT
    if (part > 0) c.drawArc(edge, edge, right, bottom, -90f, 360 * part, false, paint)
  }
}
