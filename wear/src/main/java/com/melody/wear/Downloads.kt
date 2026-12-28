// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.wear

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.json.JSONArray
import org.json.JSONObject

/** The songs kept on the watch, and the ones on their way. */
object Downloads {
  private class Kept(val song: Song, val video: String)

  private var kept: List<Kept> = emptyList()
  var waiting: List<Song> = emptyList()
    private set

  /** Playlists whose songs, also later ones, are kept. */
  private var followed: Set<String> = emptySet()

  /** The song being downloaded, 0 to 1. */
  var now: Pair<Song, Float>? = null
    private set
  var problem: String? = null
    private set

  /** The video being downloaded, which the player mustn't stop. */
  @Volatile
  var busy: String? = null
    private set
  private lateinit var app: Context
  private val file get() = File(app.filesDir, "downloads.json")

  val songs get() = kept.map { it.song }

  fun open(context: Context) {
    app = context
    if (!file.exists()) return
    try {
      val o = JSONObject(file.readText())
      kept = o.getJSONArray("songs").objects().map { Kept(Song.of(it), it.getString("video")) }
      waiting = o.getJSONArray("waiting").songs()
      val f = o.getJSONArray("followed")
      followed = (0 until f.length()).map { f.getString(it) }.toSet()
    } catch (e: Exception) {
      android.util.Log.w("Melody", "downloads: ${e.message}")
    }
    if (waiting.isNotEmpty()) start()
  }

  private fun save() {
    file.writeText(
      JSONObject()
        .put("songs", JSONArray().also { a -> kept.forEach { a.put(it.song.json().put("video", it.video)) } })
        .put("waiting", waiting.json())
        .put("followed", JSONArray(followed.toList()))
        .toString()
    )
    Screens.changed()
  }

  @Synchronized
  fun has(song: Song) = kept.any { it.song.key == song.key }

  /** The video a downloaded song was found as, so it plays without internet. */
  @Synchronized
  fun video(song: Song) = kept.find { it.song.key == song.key }?.video

  fun coming(song: Song) = waiting.any { it.key == song.key }

  fun follows(id: String) = id in followed

  @Synchronized
  fun add(songs: List<Song>) {
    problem = null
    waiting = (waiting + songs.filter { !has(it) }).distinctBy { it.key }
    save()
    if (waiting.isNotEmpty()) start()
  }

  @Synchronized
  fun follow(list: Playlist, on: Boolean) {
    followed = if (on) followed + list.id else followed - list.id
    if (on) return add(list.songs)
    val others = followed.mapNotNull(Library::list).flatMap { it.songs }.map { it.key }.toSet()
    list.songs.filter { it.key !in others }.forEach(::remove)
    save()
  }

  /** Gets the songs that followed playlists got since the last time. */
  @Synchronized
  fun follow() {
    val new = followed.mapNotNull(Library::list).flatMap { it.songs }.filter { !has(it) && !coming(it) }
    if (new.isNotEmpty()) add(new)
  }

  @Synchronized
  fun remove(song: Song) {
    waiting = waiting.filter { it.key != song.key }
    val old = kept.find { it.song.key == song.key }
    if (old != null) {
      kept = kept - old
      if (kept.none { it.video == old.video }) Files.drop(app, old.video)
    }
    save()
  }

  @Synchronized
  fun stop() {
    waiting = emptyList()
    save()
  }

  private fun start() {
    try {
      app.startForegroundService(Intent(app, DownloadService::class.java))
    } catch (e: Exception) {
      // Not from the background; it goes on when Melody is opened.
      android.util.Log.i("Melody", "downloads wait: ${e.message}")
    }
  }

  @Synchronized
  private fun got(song: Song, video: String) {
    if (!coming(song)) return
    Files.keep(app, video)
    kept = listOf(Kept(song, video)) + kept.filter { it.song.key != song.key }
    waiting = waiting.filter { it.key != song.key }
    save()
  }

  /** Works through the list; runs in the service. */
  fun work(show: () -> Unit) {
    // How often each song failed by itself, and all songs in a row.
    val tries = HashMap<String, Int>()
    var row = 0
    var pauses = 0
    while (true) {
      val left = synchronized(this) { waiting }
      val song = left.firstOrNull { (tries[it.key] ?: 0) < 2 }
      if (song == null) {
        if (left.isNotEmpty()) problem = if (left.size == 1) "1 song couldn't be downloaded" else "${left.size} songs couldn't be downloaded"
        break
      }
      now = song to 0f
      show()
      Screens.changed()
      try {
        if (app.filesDir.usableSpace < 150L * 1024 * 1024) throw Full()
        val video = YouTube.video(app, song)
        busy = video
        val file = Files.of(app, video)
        Covers.keep(app, song)
        file.await {
          if (!coming(song)) throw InterruptedException()
          if (file.progress != now?.second) {
            now = song to file.progress
            Screens.changed()
          }
        }
        got(song, video)
        row = 0
        pauses = 0
      } catch (e: Full) {
        problem = "The watch is full. Remove some downloads"
        break
      } catch (e: InterruptedException) {
        // Taken off the list.
      } catch (e: Exception) {
        android.util.Log.w("Melody", "download ${song.title}: ${e.message}")
        val online = Net.online(app)
        if (online) {
          tries[song.key] = (tries[song.key] ?: 0) + 1
          // The others go first now.
          synchronized(this) { if (coming(song)) waiting = waiting.filter { it.key != song.key } + song }
        }
        // Not about these songs: wait and go on, each time a bit later.
        if (!online || ++row >= 3) {
          if (pauses == WAITS.size) {
            problem = if (online) "YouTube doesn't answer right now" else "Waiting for internet"
            break
          }
          if (row >= 3) tries.clear()
          row = 0
          pause(if (online) "Paused, goes on soon" else "Waiting for internet", WAITS[pauses++])
        }
      }
    }
    now = null
    busy = null
    Screens.changed()
  }

  /** Ends early when "Try again" takes the problem away or the list is emptied. */
  private fun pause(why: String, seconds: Int) {
    now = null
    busy = null
    problem = why
    Screens.changed()
    val offline = !Net.online(app)
    for (i in 0 until seconds) {
      Thread.sleep(1000)
      if (problem == null || waiting.isEmpty() || (offline && Net.online(app))) break
    }
    problem = null
  }

  private val WAITS = listOf(15, 60, 180, 600)

  private class Full : Exception()
}

object Net {
  fun online(context: Context): Boolean {
    val m = context.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
    return m.getNetworkCapabilities(m.activeNetwork ?: return false)
      ?.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) == true
  }

  /** Does something over Wi-Fi if it comes up soon: through the phone's Bluetooth it takes far longer. */
  fun withWifi(context: Context, work: () -> Unit) {
    val m = context.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
    val there = CountDownLatch(1)
    val callback = object : ConnectivityManager.NetworkCallback() {
      override fun onAvailable(network: Network) {
        m.bindProcessToNetwork(network)
        there.countDown()
      }

      override fun onLost(network: Network) {
        m.bindProcessToNetwork(null)
      }
    }
    var asked = false
    try {
      m.requestNetwork(
        NetworkRequest.Builder().addTransportType(NetworkCapabilities.TRANSPORT_WIFI).build(), callback
      )
      asked = true
      there.await(12, TimeUnit.SECONDS)
    } catch (e: Exception) {
      android.util.Log.i("Melody", "no Wi-Fi: ${e.message}")
    }
    try {
      work()
    } finally {
      m.bindProcessToNetwork(null)
      if (asked) m.unregisterNetworkCallback(callback)
    }
  }
}

/** Keeps the watch awake while songs are downloaded. */
class DownloadService : Service() {
  private var working = false
  private val main = Handler(Looper.getMainLooper())

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    Library.open(this)
    show()
    if (working) return START_NOT_STICKY
    working = true
    Thread {
      val lock = (getSystemService(Context.POWER_SERVICE) as PowerManager)
        .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "melody:download")
      lock.acquire(3 * 60 * 60 * 1000L)
      try {
        Net.withWifi(this) { Downloads.work { main.post(::show) } }
      } finally {
        if (lock.isHeld) lock.release()
        main.post {
          working = false
          // Songs may have been added in the last moment.
          if (Downloads.waiting.isNotEmpty() && Downloads.problem == null) startService(Intent(this, javaClass))
          else stopSelf()
        }
      }
    }.start()
    return START_NOT_STICKY
  }

  private fun show() {
    val channel = "downloads"
    val manager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
    manager.createNotificationChannel(NotificationChannel(channel, "Downloads", NotificationManager.IMPORTANCE_LOW))
    val left = Downloads.waiting.size
    val n = Notification.Builder(this, channel)
      .setSmallIcon(R.drawable.melody_download)
      .setContentTitle(if (left == 1) "Downloading a song" else "Downloading $left songs")
      .setContentText(Downloads.now?.first?.title)
      .setOngoing(true)
      .build()
    if (Build.VERSION.SDK_INT >= 29) startForeground(2, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
    else startForeground(2, n)
  }

  /** Android ends long downloads; they go on when Melody is opened. */
  override fun onTimeout(startId: Int, type: Int) = stopSelf()
}
