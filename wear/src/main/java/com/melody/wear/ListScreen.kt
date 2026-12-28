// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.app.Activity
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.content.res.ColorStateList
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
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.TextView

/** One line of a list. */
class Row(
  val title: String,
  val subtitle: String = "",
  val icon: Int = 0,
  /** Drawn in Melody's colour, such as what plays now. */
  val bright: Boolean = false,
  val hold: (() -> Unit)? = null,
  val tap: (() -> Unit)? = null,
)

/** A screen that is a title and rows, scrolled by finger, crown or bezel. */
abstract class ListScreen : Activity() {
  protected lateinit var list: ListView
  private lateinit var heading: TextView
  private var rows: List<Row> = emptyList()
  private val changed: () -> Unit = { show() }

  protected abstract fun title(): String
  protected abstract fun rows(): List<Row>

  private val adapter = object : BaseAdapter() {
    override fun getCount() = rows.size
    override fun getItem(i: Int) = rows[i]
    override fun getItemId(i: Int) = i.toLong()
    override fun getView(i: Int, old: View?, parent: ViewGroup) = (old as? RowView ?: RowView()).apply { set(rows[i]) }
  }

  override fun onCreate(state: Bundle?) {
    super.onCreate(state)
    Library.open(this)
    Player.open(this)
    val screen = resources.displayMetrics
    heading = words(15f, ACCENT).apply {
      gravity = Gravity.CENTER
      setPadding(dp(24), dp(26), dp(24), dp(8))
    }
    list = ListView(this).apply {
      divider = null
      // Lets the last row come to the wide middle of a round screen.
      setPadding(screen.widthPixels * 7 / 100, 0, screen.widthPixels * 7 / 100, screen.heightPixels / 3)
      clipToPadding = false
      addHeaderView(heading, null, false)
    }
    list.adapter = adapter
    list.setOnItemClickListener { _, _, at, _ -> rows.getOrNull(at - 1)?.tap?.invoke() }
    list.setOnItemLongClickListener { _, _, at, _ -> rows.getOrNull(at - 1)?.hold?.invoke() != null }
    setContentView(list)
  }

  override fun onResume() {
    super.onResume()
    Screens.add(changed)
    Phone.watch(this)
    show()
  }

  override fun onPause() {
    Screens.remove(changed)
    Phone.unwatch(this)
    super.onPause()
  }

  override fun onGenericMotionEvent(e: MotionEvent): Boolean {
    list.scrollListBy(crown(this, e)?.toInt() ?: return super.onGenericMotionEvent(e))
    return true
  }

  protected fun show() {
    heading.text = title()
    rows = rows()
    adapter.notifyDataSetChanged()
  }

  private fun words(size: Float, color: Int) = TextView(this).apply {
    setTextSize(TypedValue.COMPLEX_UNIT_SP, size)
    setTextColor(color)
    ellipsize = TextUtils.TruncateAt.END
    maxLines = 1
  }

  private inner class RowView : FrameLayout(this@ListScreen) {
    private val title = words(15f, Color.WHITE)
    private val subtitle = words(12f, MUTED).apply { maxLines = 2 }
    private val icon = ImageView(context)
    private val card = GradientDrawable().apply { cornerRadius = dp(25).toFloat() }

    init {
      setPadding(0, dp(2), 0, dp(2))
      val text = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        addView(title, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        addView(subtitle, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
      }
      addView(LinearLayout(context).apply {
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = dp(50)
        setPadding(dp(16), dp(6), dp(16), dp(6))
        background = card
        addView(icon, LinearLayout.LayoutParams(dp(22), dp(22)).apply { marginEnd = dp(10) })
        addView(text, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
      }, LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    }

    fun set(row: Row) {
      title.text = row.title
      title.maxLines = if (row.subtitle.isEmpty()) 2 else 1
      subtitle.text = row.subtitle
      subtitle.visibility = if (row.subtitle.isEmpty()) View.GONE else View.VISIBLE
      icon.visibility = if (row.icon == 0) View.GONE else View.VISIBLE
      if (row.icon != 0) icon.setImageResource(row.icon)
      icon.imageTintList = ColorStateList.valueOf(if (row.bright) Color.BLACK else ACCENT)
      title.setTextColor(if (row.bright) Color.BLACK else Color.WHITE)
      subtitle.setTextColor(if (row.bright) 0xC0000000.toInt() else MUTED)
      card.setColor(if (row.bright) ACCENT else 0xFF22272B.toInt())
    }
  }
}
