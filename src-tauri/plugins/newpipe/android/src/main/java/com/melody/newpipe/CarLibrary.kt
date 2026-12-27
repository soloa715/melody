// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.newpipe

import android.content.Context
import android.content.pm.ApplicationInfo
import android.media.MediaDescription
import android.media.browse.MediaBrowser.MediaItem
import java.io.File
import org.json.JSONArray
import org.json.JSONObject

/**
 * What Android Auto and the watch can browse: a few lists that Melody writes down whenever its library
 * changes, so they are there before the app itself is open.
 */
object CarLibrary {
  const val ROOT = "root"
  private const val FILE = "car.json"
  private val FRIENDS = setOf(
    "com.google.android.projection.gearhead", // Android Auto
    "com.google.android.googlequicksearchbox", // Google Assistant
    "com.google.android.carassistant",
    "com.android.bluetooth",
  )

  /** Only Melody itself and the car and assistant apps that came with the phone. */
  fun allows(context: Context, name: String, uid: Int): Boolean {
    if (context.packageManager.getPackagesForUid(uid)?.contains(name) != true) return false
    if (name == context.packageName) return true
    if (name !in FRIENDS) return false
    return try {
      val app = context.packageManager.getApplicationInfo(name, 0)
      app.flags and (ApplicationInfo.FLAG_SYSTEM or ApplicationInfo.FLAG_UPDATED_SYSTEM_APP) != 0
    } catch (e: Exception) {
      false
    }
  }

  fun save(context: Context, json: String) {
    File(context.filesDir, FILE).writeText(json)
    Watch.lists(context)
  }

  /** The lists as they were written down, for the watch. */
  fun saved(context: Context): ByteArray? =
    File(context.filesDir, FILE).takeIf { it.exists() }?.readBytes()

  /** The lists themselves, or the entries of one. */
  fun children(context: Context, parent: String): MutableList<MediaItem> {
    val out = mutableListOf<MediaItem>()
    try {
      val file = File(context.filesDir, FILE)
      if (!file.exists()) return out
      for (section in JSONArray(file.readText()).objects()) {
        if (parent == ROOT) out.add(item(section, MediaItem.FLAG_BROWSABLE))
        else if (section.getString("id") == parent) {
          for (o in section.getJSONArray("items").objects()) out.add(item(o, MediaItem.FLAG_PLAYABLE))
        }
      }
    } catch (e: Exception) {
      android.util.Log.w("Melody", "car library: ${e.message}")
    }
    return out
  }

  private fun JSONArray.objects(): List<JSONObject> = (0 until length()).map { getJSONObject(it) }

  private fun item(o: JSONObject, flag: Int) = MediaItem(
    MediaDescription.Builder()
      .setMediaId(o.getString("id"))
      .setTitle(o.getString("title"))
      .setSubtitle(o.optString("subtitle").ifEmpty { null })
      .build(),
    flag,
  )
}
