// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.app.Activity
import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.PorterDuff
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.RippleDrawable
import android.graphics.drawable.ShapeDrawable
import android.graphics.drawable.shapes.OvalShape
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.TextUtils
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView

/** What plays, on the watch or the phone, with its buttons. The crown or bezel turns the volume. */
class PlayerActivity : Activity() {
  private lateinit var cover: ImageView
  private lateinit var ring: Ring
  private lateinit var title: TextView
  private lateinit var artist: TextView
  private lateinit var player: View
  private lateinit var toggle: ImageButton
  private lateinit var favorite: ImageButton
  private lateinit var shuffle: ImageButton
  private lateinit var karaoke: ImageButton
  private lateinit var download: ImageButton
  private lateinit var volume: View
  private lateinit var level: TextView

  private val main = Handler(Looper.getMainLooper())
  private val changed: () -> Unit = { show() }
  private val hideVolume = Runnable { showVolume(false) }
  private var turned = 0f
  private val deck get() = Deck.current(this)

  private val tick = object : Runnable {
    override fun run() {
      val now = deck.now
      if (volume.visibility != View.VISIBLE) {
        ring.part = if (now.duration > 0) now.positionNow().toFloat() / now.duration else 0f
      }
      if (now.playing) main.postDelayed(this, 1000)
    }
  }

  override fun onCreate(state: Bundle?) {
    super.onCreate(state)
    cover = ImageView(this).apply {
      scaleType = ImageView.ScaleType.CENTER_CROP
      // Dark enough to read white words on any cover.
      setColorFilter(0xA6000000.toInt(), PorterDuff.Mode.SRC_ATOP)
    }
    ring = Ring(this)
    title = words(16f, Color.WHITE).apply {
      ellipsize = TextUtils.TruncateAt.MARQUEE
      marqueeRepeatLimit = -1
      isSelected = true
      isHorizontalFadingEdgeEnabled = true
      setFadingEdgeLength(dp(10))
    }
    artist = words(13f, MUTED).apply { ellipsize = TextUtils.TruncateAt.END }

    toggle = button(R.drawable.melody_play, "Play or pause", 60, 14) { deck.press(this, "toggle") }
    toggle.background = round(ACCENT)
    toggle.imageTintList = ColorStateList.valueOf(Color.BLACK)
    val controls = row(
      button(R.drawable.melody_previous, "Previous song", 50, 11) { deck.press(this, "previous") },
      toggle,
      button(R.drawable.melody_next, "Next song", 50, 11) { deck.press(this, "next") },
    )
    favorite = button(R.drawable.melody_heart_empty, "Favorite", 38, 9) { deck.press(this, "favorite") }
    shuffle = button(R.drawable.melody_shuffle, "Shuffle", 38, 9) { deck.press(this, "shuffle") }
    karaoke = button(R.drawable.melody_mic, "Karaoke", 38, 9) { deck.press(this, "karaoke") }
    download = button(R.drawable.melody_download, "Download", 38, 9) {
      Player.song?.let { if (Downloads.has(it) || Downloads.coming(it)) Downloads.remove(it) else Downloads.add(listOf(it)) }
    }
    val more = row(
      favorite, shuffle, karaoke, download,
      button(R.drawable.melody_volume, "Volume", 38, 9) { showVolume(true) },
    )
    val lists = button(R.drawable.melody_list, "Your music", 36, 7) {
      startActivity(Intent(this, HomeActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP))
      finish()
    }
    val screen = resources.displayMetrics.widthPixels
    player = LinearLayout(this).apply {
      orientation = LinearLayout.VERTICAL
      gravity = Gravity.CENTER_HORIZONTAL
      // Near the top a round screen is narrow.
      setPadding(0, screen * 9 / 100, 0, 0)
      addView(title, LinearLayout.LayoutParams(screen * 54 / 100, WRAP_CONTENT))
      addView(artist, LinearLayout.LayoutParams(screen * 74 / 100, WRAP_CONTENT))
      addView(View(context), LinearLayout.LayoutParams(1, 0, 1f))
      addView(controls)
      addView(more)
      addView(lists)
      addView(View(context), LinearLayout.LayoutParams(1, 0, 1f))
    }

    level = words(28f, Color.WHITE)
    volume = LinearLayout(this).apply {
      gravity = Gravity.CENTER
      visibility = View.GONE
      setOnClickListener { showVolume(false) }
      addView(button(R.drawable.melody_minus, "Quieter", 50, 11) { turn(-1) })
      addView(level, LinearLayout.LayoutParams(dp(72), WRAP_CONTENT))
      addView(button(R.drawable.melody_plus, "Louder", 50, 11) { turn(1) })
    }

    setContentView(FrameLayout(this).apply {
      for (v in listOf(cover, ring, player, volume)) addView(v, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
    })
  }

  override fun onResume() {
    super.onResume()
    Library.open(this)
    Player.open(this)
    Player.hearVolume(this)
    Screens.add(changed)
    Phone.watch(this)
    show()
  }

  override fun onPause() {
    Screens.remove(changed)
    Phone.unwatch(this)
    main.removeCallbacksAndMessages(null)
    volume.visibility = View.GONE
    player.visibility = View.VISIBLE
    super.onPause()
  }

  override fun onGenericMotionEvent(e: MotionEvent): Boolean {
    val by = crown(this, e) ?: return super.onGenericMotionEvent(e)
    turned += by
    val step = dp(28)
    val steps = (turned / step).toInt()
    if (steps != 0) {
      turned -= steps * step
      showVolume(true)
      // Clockwise is louder, like the watch's own volume.
      turn(steps)
    }
    return true
  }

  private fun turn(by: Int) {
    showVolume(true)
    deck.turn(this, by)
  }

  private fun showVolume(on: Boolean) {
    main.removeCallbacks(hideVolume)
    volume.visibility = if (on) View.VISIBLE else View.GONE
    player.visibility = if (on) View.INVISIBLE else View.VISIBLE
    if (on) main.postDelayed(hideVolume, 3000)
    show()
  }

  private fun show() {
    val here = Deck.here(this)
    val now = deck.now
    val song = Player.song
    title.set(now.title.ifEmpty { "Melody" })
    // Something wrong needs the room more than the singer does.
    val why = deck.problem
    artist.maxLines = if (why == null) 1 else 3
    artist.setTextColor(if (why == null) MUTED else ACCENT)
    artist.set(why ?: now.artist.ifEmpty { if (now.title.isEmpty()) "Pick something to play" else "" })
    if (now.cover == null) cover.setImageDrawable(ColorDrawable(Color.BLACK)) else cover.setImageBitmap(now.cover)
    toggle.setImageResource(if (now.playing) R.drawable.melody_pause else R.drawable.melody_play)
    favorite.setImageResource(if (now.favorite) R.drawable.melody_heart else R.drawable.melody_heart_empty)
    for ((view, on) in listOf(favorite to now.favorite, shuffle to now.shuffle, karaoke to now.karaoke)) {
      view.imageTintList = ColorStateList.valueOf(if (on) ACCENT else Color.WHITE)
      view.isSelected = on
    }
    karaoke.visibility = if (here) View.GONE else View.VISIBLE
    download.visibility = if (here) View.VISIBLE else View.GONE
    val kept = song != null && Downloads.has(song)
    download.setImageResource(if (kept) R.drawable.melody_done else R.drawable.melody_download)
    download.imageTintList =
      ColorStateList.valueOf(if (song != null && (kept || Downloads.coming(song))) ACCENT else Color.WHITE)
    level.set(deck.volume?.let { "$it" } ?: "–")
    if (volume.visibility == View.VISIBLE) ring.part = (deck.volume ?: 0) / 100f
    main.removeCallbacks(tick)
    tick.run()
  }

  /** Setting the same words again would start the scrolling title over. */
  private fun TextView.set(words: String) {
    if (text.toString() != words) text = words
  }

  private fun words(size: Float, color: Int) = TextView(this).apply {
    setTextSize(TypedValue.COMPLEX_UNIT_SP, size)
    setTextColor(color)
    gravity = Gravity.CENTER
    isSingleLine = size != 13f
    includeFontPadding = false
    setPadding(0, dp(2), 0, 0)
  }

  private fun row(vararg views: View) = LinearLayout(this).apply {
    gravity = Gravity.CENTER
    for (v in views) addView(v)
  }

  private fun round(color: Int) = RippleDrawable(
    ColorStateList.valueOf(0x40FFFFFF), ShapeDrawable(OvalShape()).apply { paint.color = color }, null
  )

  private fun button(icon: Int, what: String, size: Int, inside: Int, press: () -> Unit) = ImageButton(this).apply {
    setImageResource(icon)
    contentDescription = what
    scaleType = ImageView.ScaleType.FIT_CENTER
    background = round(Color.TRANSPARENT)
    imageTintList = ColorStateList.valueOf(Color.WHITE)
    setPadding(dp(inside), dp(inside), dp(inside), dp(inside))
    layoutParams = LinearLayout.LayoutParams(dp(size), dp(size))
    setOnClickListener { press() }
  }
}
