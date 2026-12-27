// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.content.Context
import android.view.InputDevice
import android.view.MotionEvent
import android.view.ViewConfiguration

const val ACCENT = 0xFFF0B44C.toInt()
const val MUTED = 0xFFB4BAC0.toInt()

fun Context.dp(n: Int) = Math.round(n * resources.displayMetrics.density)

/** How far a turn of the crown or bezel goes, in pixels (down is positive), or null for other events. */
fun crown(context: Context, e: MotionEvent): Float? {
  if (e.action != MotionEvent.ACTION_SCROLL || !e.isFromSource(InputDevice.SOURCE_ROTARY_ENCODER)) return null
  return -e.getAxisValue(MotionEvent.AXIS_SCROLL) * ViewConfiguration.get(context).scaledVerticalScrollFactor
}
