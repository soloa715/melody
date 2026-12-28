// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.newpipe

/** Button presses (play, pause, next…) waiting for Melody to pick them up. */
object Actions {
  /** On the intent that opens Melody: what to do once it is ready. */
  const val EXTRA = "melody.action"

  private val pending = ArrayDeque<String>()
  private var waiter: ((String) -> Unit)? = null

  /** Whether the app is open and takes presses right away. */
  @get:Synchronized
  val listening get() = waiter != null

  /** Whether a press is still waiting for the app. */
  @get:Synchronized
  val stuck get() = waiter == null && pending.isNotEmpty()

  @Synchronized
  fun push(action: String) {
    val w = waiter
    if (w != null) {
      waiter = null
      w(action)
    } else {
      pending.addLast(action)
      while (pending.size > 20) pending.removeFirst()
    }
  }

  /** Forgets presses nobody took, so they don't surprise anyone later. */
  @Synchronized
  fun drop() = pending.clear()

  @Synchronized
  fun wait(then: (String) -> Unit) {
    val next = pending.removeFirstOrNull()
    if (next != null) then(next) else waiter = then
  }
}
