// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.text.TextUtils
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.BaseAdapter
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.TextView

/** The mixes, playlists and songs of the phone; opened again with a list's id for what's in it. */
class ListsActivity : Activity() {
  private lateinit var list: ListView
  private var rows: List<Phone.Entry> = emptyList()
  private val inside by lazy { intent.getStringExtra(LIST) }
  private val changed: () -> Unit = { show() }

  private val adapter = object : BaseAdapter() {
    override fun getCount() = rows.size
    override fun getItem(i: Int) = rows[i]
    override fun getItemId(i: Int) = i.toLong()
    override fun getView(i: Int, old: View?, parent: ViewGroup): View {
      val row = old as? Row ?: Row()
      row.title.text = rows[i].title
      row.subtitle.text = rows[i].subtitle
      row.subtitle.visibility = if (rows[i].subtitle.isEmpty()) View.GONE else View.VISIBLE
      return row
    }
  }

  override fun onCreate(state: Bundle?) {
    super.onCreate(state)
    val screen = resources.displayMetrics
    list = ListView(this).apply {
      divider = null
      isVerticalScrollBarEnabled = true
      // Lets the first and last row come to the wide middle of a round screen.
      setPadding(screen.widthPixels * 8 / 100, 0, screen.widthPixels * 8 / 100, screen.heightPixels / 3)
      clipToPadding = false
      addHeaderView(words(15f, ACCENT).apply {
        text = intent.getStringExtra(TITLE) ?: "Your music"
        gravity = Gravity.CENTER
        setPadding(dp(16), dp(26), dp(16), dp(8))
      }, null, false)
    }
    list.adapter = adapter
    list.setOnItemClickListener { _, _, at, _ -> rows.getOrNull(at - 1)?.let(::pick) }
    setContentView(list)
  }

  override fun onResume() {
    super.onResume()
    Phone.watch(this, changed)
  }

  override fun onPause() {
    Phone.unwatch(this, changed)
    super.onPause()
  }

  override fun onGenericMotionEvent(e: MotionEvent): Boolean {
    list.scrollListBy(crown(this, e)?.toInt() ?: return super.onGenericMotionEvent(e))
    return true
  }

  private fun show() {
    val lists = Phone.lists
    rows = if (inside != null) lists.find { it.id == inside }?.items.orEmpty()
      else lists.map { Phone.Entry(it.id, it.title, "") }
    if (rows.isEmpty()) rows = listOf(Phone.Entry("", "Nothing here yet", "Open Melody on your phone once"))
    adapter.notifyDataSetChanged()
  }

  private fun pick(row: Phone.Entry) {
    if (row.id.isEmpty()) return
    if (inside == null) {
      startActivity(
        Intent(this, ListsActivity::class.java).putExtra(LIST, row.id).putExtra(TITLE, row.title)
      )
    } else {
      Phone.press(this, "play:${row.id}")
      startActivity(Intent(this, PlayerActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP))
      finish()
    }
  }

  private fun words(size: Float, color: Int) = TextView(this).apply {
    setTextSize(TypedValue.COMPLEX_UNIT_SP, size)
    setTextColor(color)
    ellipsize = TextUtils.TruncateAt.END
    maxLines = 1
  }

  private inner class Row : FrameLayout(this@ListsActivity) {
    val title = words(15f, Color.WHITE)
    val subtitle = words(12f, MUTED)

    init {
      setPadding(0, dp(2), 0, dp(2))
      addView(LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = dp(50)
        setPadding(dp(18), dp(6), dp(18), dp(6))
        background = GradientDrawable().apply {
          setColor(0xFF22272B.toInt())
          cornerRadius = dp(25).toFloat()
        }
        addView(title, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        addView(subtitle, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
      }, LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    }
  }

  private companion object {
    const val LIST = "list"
    const val TITLE = "title"
  }
}
