// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/** Covers, kept small and in files so they also show without internet. */
object Covers {
  private const val SIDE = 400
  private val memory = LruCache<String, Bitmap>(6)

  private fun name(url: String) = Integer.toHexString(url.hashCode()) + url.length + ".jpg"
  private fun kept(context: Context, url: String) = File(context.filesDir, "covers/${name(url)}")
  private fun cached(context: Context, url: String) = File(context.cacheDir, "covers/${name(url)}")

  /** Not on the main thread. */
  fun get(context: Context, song: Song): Bitmap? {
    val url = song.art ?: return null
    memory.get(url)?.let { return it }
    val file = listOf(kept(context, url), cached(context, url)).find { it.exists() }
      ?: fetch(url, cached(context, url)) ?: return null
    return BitmapFactory.decodeFile(file.path)?.also { memory.put(url, it) }
  }

  /** For a download. A song without its cover is still fine. */
  fun keep(context: Context, song: Song) {
    val url = song.art ?: return
    if (get(context, song) == null) return
    val to = kept(context, url)
    to.parentFile?.mkdirs()
    cached(context, url).takeIf { it.exists() }?.renameTo(to)
  }

  private fun fetch(url: String, to: File): File? = try {
    val c = URL(url).openConnection() as HttpURLConnection
    c.connectTimeout = 10_000
    c.readTimeout = 15_000
    val bytes = c.inputStream.use { it.readBytes() }
    val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, size)
    var by = 1
    while (minOf(size.outWidth, size.outHeight) / (by * 2) >= SIDE) by *= 2
    val b = BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = by })
    // Video pictures are wide; the middle of them is the cover.
    val side = minOf(b.width, b.height)
    val square = Bitmap.createBitmap(b, (b.width - side) / 2, (b.height - side) / 2, side, side)
    to.parentFile?.mkdirs()
    to.outputStream().use { square.compress(Bitmap.CompressFormat.JPEG, 85, it) }
    to
  } catch (e: Exception) {
    null
  }
}
