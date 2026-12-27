// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.content.Context
import android.media.MediaDataSource
import java.io.File
import java.io.IOException
import java.io.InterruptedIOException
import java.io.RandomAccessFile
import java.net.HttpURLConnection
import java.net.URL

/**
 * A song's audio on its way from YouTube into a file. It can be played while it grows.
 * Fetching it whole and quickly lets the watch's radio sleep for the rest of the song.
 */
class SongFile(private val target: File, private val audio: () -> YouTube.Audio) {
  private val part = File("${target.path}.${System.nanoTime()}.part")
  private val lock = Object()
  private var have = 0L
  /** Not `size`: inside source() that would be the player's own getSize(). */
  private var total = -1L
  private var closed = false

  /** Why it stopped. */
  var trouble: Exception? = null
    private set

  val done get() = synchronized(lock) { total >= 0 && have >= total }

  /** 0 to 1 */
  val progress get() = synchronized(lock) { if (total > 0) have.toFloat() / total else 0f }

  init {
    if (target.exists()) {
      have = target.length()
      total = have
    } else {
      Thread(::fetch, "song").start()
    }
  }

  fun close() = synchronized(lock) {
    closed = true
    lock.notifyAll()
  }

  /** Waits until it is all here. */
  fun await(step: () -> Unit) {
    while (true) {
      step()
      synchronized(lock) {
        trouble?.let { throw it }
        if (closed) throw InterruptedIOException("Stopped")
        if (total >= 0 && have >= total) return
        lock.wait(500)
      }
    }
  }

  private fun fetch() {
    try {
      target.parentFile?.mkdirs()
      RandomAccessFile(part, "rw").use { out ->
        out.setLength(0)
        var from = audio()
        var tries = 0
        while (!closed && !done) {
          try {
            val before = have
            val code = fetchSome(from, out)
            if (code == 403 || code == 410) {
              // The address ran out.
              if (tries++ >= 2) throw IOException("YouTube refused the song")
              from = audio()
            } else if (have > before) {
              tries = 0
            } else if (tries++ >= 4) {
              throw IOException("YouTube sent nothing")
            }
          } catch (e: IOException) {
            if (closed || tries++ >= 5) throw e
            // Between Bluetooth and Wi-Fi the connection is gone for a moment.
            Thread.sleep(1000L * tries)
          }
        }
      }
      synchronized(lock) {
        if (!closed || done) part.renameTo(target) else part.delete()
      }
    } catch (e: Exception) {
      part.delete()
      synchronized(lock) { trouble = e }
    }
    synchronized(lock) { lock.notifyAll() }
  }

  private fun fetchSome(from: YouTube.Audio, out: RandomAccessFile): Int {
    val c = URL(from.url).openConnection() as HttpURLConnection
    try {
      c.connectTimeout = 15_000
      c.readTimeout = 20_000
      from.headers.forEach(c::setRequestProperty)
      c.setRequestProperty("Accept-Encoding", "identity")
      // YouTube's audio host serves at most this much per request.
      c.setRequestProperty("Range", "bytes=$have-${have + CHUNK - 1}")
      val code = c.responseCode
      if (code == 403 || code == 410) return code
      if (code != 206 && code != 200) throw IOException("YouTube answered $code")
      if (code == 200 && have > 0) throw IOException("YouTube started over")
      val all = c.getHeaderField("Content-Range")?.substringAfter('/')?.toLongOrNull()
        ?: c.contentLengthLong
      if (all <= 0) throw IOException("YouTube didn't say how long the song is")
      synchronized(lock) {
        total = all
        lock.notifyAll()
      }
      val buffer = ByteArray(32 * 1024)
      c.inputStream.use { input ->
        while (!closed) {
          val n = input.read(buffer)
          if (n < 0) break
          synchronized(lock) {
            out.seek(have)
            out.write(buffer, 0, n)
            have += n
            lock.notifyAll()
          }
        }
      }
      return code
    } finally {
      c.disconnect()
    }
  }

  /** For the player: reads what is there and waits for what isn't yet. */
  fun source() = object : MediaDataSource() {
    private var file: RandomAccessFile? = null
    private var over = false

    override fun getSize(): Long {
      waitFor(0)
      return synchronized(lock) { total }
    }

    override fun readAt(at: Long, buffer: ByteArray, offset: Int, count: Int): Int {
      if (count == 0) return 0
      val there = waitFor(at)
      if (there <= 0) return -1
      val f = file ?: RandomAccessFile(if (part.exists()) part else target, "r").also { file = it }
      f.seek(at)
      return f.read(buffer, offset, minOf(count.toLong(), there).toInt())
    }

    /** How many bytes can be read from there on; 0 at the end. */
    private fun waitFor(at: Long): Long = synchronized(lock) {
      while (true) {
        if (over || closed && have <= at) throw IOException("Stopped")
        if (have > at) return have - at
        if (total >= 0 && at >= total) return 0
        trouble?.let { throw IOException(it) }
        lock.wait(1000)
      }
      @Suppress("UNREACHABLE_CODE") 0
    }

    override fun close() {
      synchronized(lock) {
        over = true
        lock.notifyAll()
      }
      file?.close()
    }
  }

  private companion object {
    const val CHUNK = 10L * 1024 * 1024
  }
}

/** The song files: downloads, which stay, and a cache of what was played lately. */
object Files {
  private const val CACHED = 40
  private val open = mutableMapOf<String, SongFile>()
  private var tidy = false

  private fun kept(context: Context, video: String) = File(context.filesDir, "songs/$video")
  private fun cached(context: Context, video: String) = File(context.cacheDir, "songs/$video")

  @Synchronized
  fun of(context: Context, video: String): SongFile {
    if (!tidy) {
      tidy = true
      // Halves from when Melody was last closed.
      File(context.cacheDir, "songs").listFiles().orEmpty().filter { it.name.endsWith(".part") }.forEach { it.delete() }
    }
    val kept = kept(context, video)
    if (kept.exists()) return SongFile(kept) { throw IOException("Gone") }
    open[video]?.let { if (it.trouble == null) return it }
    val file = cached(context, video)
    file.setLastModified(System.currentTimeMillis())
    return SongFile(file) { YouTube.audio(video) }.also { open[video] = it }
  }

  /** Stops fetching what nobody waits for any more. */
  @Synchronized
  fun only(context: Context, videos: Set<String>) {
    val old = open.filterKeys { it !in videos }
    old.forEach { (video, file) ->
      if (!file.done) file.close()
      open.remove(video)
    }
    File(context.cacheDir, "songs").listFiles().orEmpty()
      .filter { !it.name.endsWith(".part") && it.name !in videos }
      .sortedByDescending { it.lastModified() }.drop(CACHED).forEach { it.delete() }
  }

  /** Keeps a finished song as a download; answers its size. */
  @Synchronized
  fun keep(context: Context, video: String): Long {
    val to = kept(context, video)
    if (!to.exists()) {
      to.parentFile?.mkdirs()
      if (!cached(context, video).renameTo(to)) throw IOException("Couldn't keep the song")
      open.remove(video)
    }
    return to.length()
  }

  fun has(context: Context, video: String) = kept(context, video).exists()
  fun drop(context: Context, video: String) = kept(context, video).delete()
}
