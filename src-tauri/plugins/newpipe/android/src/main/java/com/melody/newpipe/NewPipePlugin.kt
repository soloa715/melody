// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.newpipe

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.media.AudioManager
import android.net.ConnectivityManager
import android.net.wifi.WifiManager
import android.os.Build
import android.view.View
import android.view.ViewGroup
import android.view.WindowInsets
import android.view.WindowManager
import android.webkit.WebView
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.util.concurrent.Executors

@InvokeArg
class SearchArgs {
  lateinit var site: String
  lateinit var query: String
}

@InvokeArg
class OpenArgs {
  lateinit var url: String
  var max: Int = 1000
}

@InvokeArg
class UrlArgs {
  lateinit var url: String
  var low: Boolean = false
}

@InvokeArg
class CarLibraryArgs {
  lateinit var json: String
}

@InvokeArg
class CarStartArgs {
  var ask: Boolean = false
}

@InvokeArg
class ShareArgs {
  var on: Boolean = false
}

@InvokeArg
class DownloadingArgs {
  var left: Int = 0
}

@InvokeArg
class KeepAwakeArgs {
  var on: Boolean = false
}

@InvokeArg
class VolumeArgs {
  var set: Double? = null
}

@InvokeArg
class NowPlayingArgs {
  var title: String = ""
  var artist: String = ""
  var playing: Boolean = false
  var favorite: Boolean = false
  var shuffle: Boolean = false
  var karaoke: Boolean = false
  var stop: Boolean = false
  var art: String? = null
  var duration: Double = 0.0
  var position: Double = 0.0
}

/**
 * Melody's Android side: YouTube through NewPipeExtractor, and the
 * playback service that keeps music going with the screen off.
 */
@TauriPlugin(
  permissions = [
    Permission(strings = [Manifest.permission.READ_MEDIA_AUDIO], alias = "audio"),
    Permission(strings = [Manifest.permission.READ_EXTERNAL_STORAGE], alias = "storage"),
    Permission(strings = [Manifest.permission.POST_NOTIFICATIONS], alias = "notifications"),
  ]
)
class NewPipePlugin(private val activity: Activity) : Plugin(activity) {
  private var multicast: WifiManager.MulticastLock? = null

  // Network work can't run on the thread commands arrive on.
  private val pool = Executors.newFixedThreadPool(4)

  override fun load(webView: WebView) {
    super.load(webView)
    // The player moves to the next song on its own, without a tap.
    webView.settings.mediaPlaybackRequiresUserGesture = false
    keepClearOfSystemBars(webView)
    hearOtherDevices()
    takeAction(activity.intent)
  }

  override fun onNewIntent(intent: Intent) = takeAction(intent)

  /** Melody was opened by a button of its widget. */
  private fun takeAction(intent: Intent?) {
    intent?.getStringExtra(Actions.EXTRA)?.let {
      intent.removeExtra(Actions.EXTRA)
      Actions.push(it)
    }
  }

  /** Without this lock many phones drop the broadcasts Melody devices find each other by. */
  private fun hearOtherDevices() {
    try {
      val wifi = activity.applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
      multicast = wifi.createMulticastLock("melody").apply {
        setReferenceCounted(false)
        acquire()
      }
    } catch (e: Exception) {
      android.util.Log.w("Melody", "multicast lock: ${e.message}")
    }
  }

  /**
   * Newer Android draws apps under the status and navigation bars. Pads the page's
   * container so nothing hides behind them, and paints the strips in Melody's colour.
   */
  private fun keepClearOfSystemBars(webView: WebView) {
    val parent = webView.parent as? ViewGroup ?: return
    parent.setBackgroundColor(Color.parseColor("#101214"))
    parent.setOnApplyWindowInsetsListener { v: View, insets: WindowInsets ->
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
        val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
        v.setPadding(bars.left, bars.top, bars.right, bars.bottom)
        // Handled here, so the page's own safe-area padding doesn't double it.
        WindowInsets.CONSUMED
      } else {
        @Suppress("DEPRECATION")
        v.setPadding(
          insets.systemWindowInsetLeft,
          insets.systemWindowInsetTop,
          insets.systemWindowInsetRight,
          insets.systemWindowInsetBottom
        )
        @Suppress("DEPRECATION")
        insets.consumeSystemWindowInsets()
      }
    }
    parent.requestApplyInsets()
  }

  private fun answer(invoke: Invoke, work: () -> String) {
    pool.execute {
      try {
        val out = JSObject()
        out.put("json", work())
        invoke.resolve(out)
      } catch (e: Throwable) {
        invoke.reject(e.message ?: e.javaClass.simpleName)
      }
    }
  }

  @Command
  fun search(invoke: Invoke) {
    val a = invoke.parseArgs(SearchArgs::class.java)
    answer(invoke) { Extract.search(a.site, a.query) }
  }

  @Command
  fun open(invoke: Invoke) {
    val a = invoke.parseArgs(OpenArgs::class.java)
    answer(invoke) { Extract.open(a.url, a.max) }
  }

  @Command
  fun resolve(invoke: Invoke) {
    val a = invoke.parseArgs(UrlArgs::class.java)
    answer(invoke) { Extract.resolve(a.url, a.low) }
  }

  /** Asks for the music-library (and, on Android 13+, notification) permission. */
  @Command
  fun askPermissions(invoke: Invoke) {
    val aliases = if (Build.VERSION.SDK_INT >= 33) arrayOf("audio", "notifications")
      else arrayOf("storage")
    if (aliases.all { getPermissionState(it) == app.tauri.PermissionState.GRANTED }) {
      permsDone(invoke)
    } else {
      requestPermissionForAliases(aliases, invoke, "permsDone")
    }
  }

  @PermissionCallback
  private fun permsDone(invoke: Invoke) {
    val music = if (Build.VERSION.SDK_INT >= 33) "audio" else "storage"
    val out = JSObject()
    out.put("music", getPermissionState(music) == app.tauri.PermissionState.GRANTED)
    invoke.resolve(out)
  }

  /** Keeps the screen on while the lyrics are open. */
  @Command
  fun keepAwake(invoke: Invoke) {
    val on = invoke.parseArgs(KeepAwakeArgs::class.java).on
    activity.runOnUiThread {
      val flag = WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
      if (on) activity.window.addFlags(flag) else activity.window.clearFlags(flag)
      invoke.resolve()
    }
  }

  /**
   * Answers the phone's media volume (0 to 1), setting it first when asked. This is the
   * one the volume keys change, so another device controls the same thing.
   */
  @Command
  fun volume(invoke: Invoke) {
    val to = invoke.parseArgs(VolumeArgs::class.java).set
    try {
      val audio = activity.getSystemService(Context.AUDIO_SERVICE) as AudioManager
      val music = AudioManager.STREAM_MUSIC
      val max = audio.getStreamMaxVolume(music).coerceAtLeast(1)
      if (to != null) {
        // Quiet but not silent stays audible.
        val step = Math.round(to.coerceIn(0.0, 1.0) * max).toInt()
        audio.setStreamVolume(music, if (to > 0.0) step.coerceAtLeast(1) else 0, 0)
      }
      val out = JSObject()
      out.put("level", audio.getStreamVolume(music).toDouble() / max)
      invoke.resolve(out)
    } catch (e: Exception) {
      // Do Not Disturb can forbid it.
      invoke.reject(e.message ?: "volume")
    }
  }

  /** Whether the internet connection is one that's paid by use, such as mobile data. */
  @Command
  fun network(invoke: Invoke) {
    val m = activity.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
    val out = JSObject()
    out.put("metered", m.isActiveNetworkMetered)
    invoke.resolve(out)
  }

  /** The lists Android Auto shows. */
  @Command
  fun carLibrary(invoke: Invoke) {
    val a = invoke.parseArgs(CarLibraryArgs::class.java)
    pool.execute {
      try {
        CarLibrary.save(activity.applicationContext, a.json)
        activity.runOnUiThread { PlaybackService.libraryChanged() }
        invoke.resolve()
      } catch (e: Exception) {
        invoke.reject(e.message ?: "car library")
      }
    }
  }

  /** The songs a watch can play by itself. */
  @Command
  fun watchLibrary(invoke: Invoke) {
    val a = invoke.parseArgs(CarLibraryArgs::class.java)
    answer(invoke) {
      Watch.library(activity.applicationContext, a.json)
      ""
    }
  }

  /** Whether the car may open Melody; with `ask`, shows the phone's setting for it. */
  @Command
  fun carStart(invoke: Invoke) {
    val a = invoke.parseArgs(CarStartArgs::class.java)
    if (a.ask) {
      try {
        activity.startActivity(
          Intent(
            android.provider.Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
            android.net.Uri.parse("package:${activity.packageName}"),
          )
        )
      } catch (e: Exception) {
        return invoke.reject("This phone has no such setting")
      }
    }
    val out = JSObject()
    out.put("allowed", android.provider.Settings.canDrawOverlays(activity))
    invoke.resolve(out)
  }

  /** Keeps Melody awake for the devices that play from this phone. */
  @Command
  fun share(invoke: Invoke) {
    val a = invoke.parseArgs(ShareArgs::class.java)
    try {
      val ctx = activity.applicationContext
      if (a.on) ShareService.start(ctx) else ShareService.stop()
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject(e.message ?: "sharing")
    }
  }

  /** Keeps Melody awake while songs are downloaded, also with the screen off. */
  @Command
  fun downloading(invoke: Invoke) {
    val a = invoke.parseArgs(DownloadingArgs::class.java)
    try {
      ShareService.downloads(activity.applicationContext, a.left)
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject(e.message ?: "downloading")
    }
  }

  /** Waits for the next button press in the notification or on a headset. */
  @Command
  fun nextAction(invoke: Invoke) {
    Actions.wait { action ->
      val out = JSObject()
      out.put("action", action)
      invoke.resolve(out)
    }
  }

  /** Shows what's playing in the notification, starting or stopping the service. */
  @Command
  fun nowPlaying(invoke: Invoke) {
    val a = invoke.parseArgs(NowPlayingArgs::class.java)
    val ctx = activity.applicationContext
    val intent = Intent(ctx, PlaybackService::class.java)
      .setAction(if (a.stop) PlaybackService.STOP else PlaybackService.UPDATE)
      .putExtra("title", a.title)
      .putExtra("artist", a.artist)
      .putExtra("playing", a.playing)
      .putExtra("favorite", a.favorite)
      .putExtra("shuffle", a.shuffle)
      .putExtra("karaoke", a.karaoke)
      .putExtra("art", a.art)
      .putExtra("duration", (a.duration * 1000).toLong())
      .putExtra("position", (a.position * 1000).toLong())
    try {
      if (a.stop || PlaybackService.running) {
        // A running service just takes the update (no new-service limits apply).
        if (a.stop && !PlaybackService.running) return invoke.resolve()
        ctx.startService(intent)
      } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
        ctx.startForegroundService(intent)
      } else {
        ctx.startService(intent)
      }
      invoke.resolve()
    } catch (e: Exception) {
      // Android refuses a new foreground service while the app is in the background.
      invoke.reject(e.message ?: "service")
    }
  }
}
