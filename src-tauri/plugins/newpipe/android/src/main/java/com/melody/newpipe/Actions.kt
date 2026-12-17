// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.newpipe

/** Button presses (play, pause, next…) waiting for Melody to pick them up. */
object Actions {
  private val pending = ArrayDeque<String>()
  private var waiter: ((String) -> Unit)? = null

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

  @Synchronized
  fun wait(then: (String) -> Unit) {
    val next = pending.removeFirstOrNull()
    if (next != null) then(next) else waiter = then
  }
}
