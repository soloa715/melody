// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import java.text.Normalizer
import kotlin.math.abs

/** The song that is looked for. */
class Wanted(val title: String, val artist: String, val length: Int)

/** A search result. */
class Found(val video: String, val title: String, val artist: String, val length: Int)

/**
 * Picks the right recording from YouTube Music's results. A short version of what the
 * phone does (sources/catalog.rs); songs the phone has matched before don't need it.
 */
object Match {
  private val OTHER = listOf(
    "karaoke", "instrumental", "cover", "remix", "remixed", "rmx", "bootleg", "mashup", "remake", "live",
    "acoustic", "slowed", "sped up", "speed up", "nightcore", "8d", "reverb", "loop", "tribute", "workout",
    "phonk", "ريمكس", "ريميكس", "رمكس", "كاريوكي", "مسرع", "بطيء", "רמיקס", "קאבר", "קריוקי",
  )

  fun queries(w: Wanted): List<String> =
    listOf("${w.artist} ${bare(w.title)}", "${w.title} ${w.artist.substringBefore(", ")}").distinct()

  /** The results worth playing, best first. Remixes, covers and the like only with `any`. */
  fun best(w: Wanted, found: List<Found>, any: Boolean = false): List<Found> = found
    .mapIndexedNotNull { i, f -> score(w, f)?.takeIf { any || it >= 20 }?.let { Triple(it, i, f) } }
    .sortedWith(compareByDescending<Triple<Int, Int, Found>> { it.first }.thenBy { it.second })
    .map { it.third }

  /** Higher is better, null for another song. */
  private fun score(w: Wanted, f: Found): Int? {
    val off = if (w.length > 0 && f.length > 0) abs(w.length - f.length) else 5
    val want = fold(bare(w.title))
    val got = fold(bare(f.title))
    val title = when {
      want.isEmpty() || got.isEmpty() -> 0
      want == got -> 40
      " $got ".contains(" $want ") || " $want ".contains(" $got ") -> 30
      else -> 30 * want.split(' ').toSet().intersect(got.split(' ').toSet()).size /
        maxOf(want.split(' ').size, got.split(' ').size)
    }
    // A video often has the singer in its title, not in its channel's name.
    val heading = fold(f.title).replace(" ", "")
    val singer = credits(w.artist).any { a ->
      heading.contains(a) || credits(f.artist).any { it.contains(a) || a.contains(it) }
    }
    // Names in another alphabet can't be compared, the length can.
    val foreign = arabic(w.title + w.artist) != arabic(f.title + f.artist) || !(latin(want) && latin(got))
    if (off > 20) return null
    if (title < 15 && !(foreign && off <= 2)) return null
    if (!singer && !foreign) return null
    var s = title + (if (singer) 30 else 0) - minOf(off, 20) * 2
    val full = " ${fold(w.title)} "
    val other = " ${fold(f.title)} "
    if (OTHER.any { " ${fold(it)} ".let { v -> full.contains(v) != other.contains(v) } }) s -= 60
    return s
  }

  private fun credits(artist: String) =
    artist.split(Regex(",|&| x | feat\\.? | ft\\.? | and ", RegexOption.IGNORE_CASE))
      .map { fold(it).replace(" ", "") }.filter { it.length > 1 }

  private fun arabic(s: String) = s.any { it in '\u0600'..'\u06ff' }
  private fun latin(s: String) = s.none { it.isLetter() && it > '\u024f' }

  /** Without what stands in brackets and after a dash: (feat. X), - Remastered 2009… */
  private fun bare(s: String): String {
    val b = s.replace(Regex("[(\\[{][^)\\]}]*[)\\]}]"), " ").trim()
    val tail = b.substringAfter(" - ", "").lowercase()
    val note = Regex("remaster|live|version|edit|mix|mono|stereo|single|demo|acoustic|bonus|deluxe|^\\d+$")
    return (if (tail.isNotEmpty() && note.containsMatchIn(tail)) b.substringBefore(" - ") else b).ifEmpty { s }
  }

  /** Lowercase letters and digits of every script, without accents. */
  fun fold(s: String): String {
    val out = StringBuilder()
    for (c in Normalizer.normalize(s.lowercase(), Normalizer.Form.NFD)) {
      when (c) {
        in '\u0300'..'\u036f', in '\u064b'..'\u0655', '\u0640', '\'', '’' -> {}
        'ø' -> out.append('o')
        'ı' -> out.append('i')
        'ł' -> out.append('l')
        'ة' -> out.append('ه')
        'ى' -> out.append('ي')
        '&' -> out.append(" and ")
        else -> out.append(if (c.isLetterOrDigit()) c else ' ')
      }
    }
    return out.trim().split(Regex(" +")).joinToString(" ")
  }
}
