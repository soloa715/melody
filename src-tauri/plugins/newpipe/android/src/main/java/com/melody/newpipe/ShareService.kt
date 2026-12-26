// SPDX-License-Identifier: GPL-3.0-or-later
package com.melody.newpipe

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.IBinder
import android.os.PowerManager

/**
 * Keeps Melody awake while this is the main phone, so another phone can play from it with
 * the screen off and nothing playing here.
 */
class ShareService : Service() {
  companion object {
    private const val STOP = "com.melody.STOP_SHARING"
    private const val CHANNEL = "sharing"
    private const val ID = 2

    fun start(context: Context) {
      val i = Intent(context, ShareService::class.java)
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) context.startForegroundService(i)
      else context.startService(i)
    }

    fun stop(context: Context) {
      context.stopService(Intent(context, ShareService::class.java))
    }
  }

  private var wake: PowerManager.WakeLock? = null
  private var wifi: WifiManager.WifiLock? = null

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    if (intent?.action == STOP) {
      Actions.push("unshare")
      stopSelf()
      return START_NOT_STICKY
    }
    try {
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        startForeground(ID, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
      } else {
        startForeground(ID, notification())
      }
      stayAwake()
    } catch (e: Exception) {
      android.util.Log.w("Melody", "sharing: ${e.message}")
      stopSelf()
    }
    return START_NOT_STICKY
  }

  private fun stayAwake() {
    if (wake != null) return
    val power = getSystemService(POWER_SERVICE) as PowerManager
    wake = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "melody:sharing").apply {
      setReferenceCounted(false)
      acquire()
    }
    val m = applicationContext.getSystemService(WIFI_SERVICE) as WifiManager
    @Suppress("DEPRECATION")
    wifi = m.createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "melody:sharing").apply {
      setReferenceCounted(false)
      acquire()
    }
  }

  private fun notification(): Notification {
    val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      val ch = NotificationChannel(CHANNEL, "Main phone", NotificationManager.IMPORTANCE_LOW)
      ch.setShowBadge(false)
      (getSystemService(NOTIFICATION_SERVICE) as NotificationManager).createNotificationChannel(ch)
      Notification.Builder(this, CHANNEL)
    } else {
      @Suppress("DEPRECATION") Notification.Builder(this)
    }
    val open = packageManager.getLaunchIntentForPackage(packageName)?.let {
      PendingIntent.getActivity(this, 0, it, PendingIntent.FLAG_IMMUTABLE)
    }
    val stop = PendingIntent.getService(
      this, 1, Intent(this, ShareService::class.java).setAction(STOP), PendingIntent.FLAG_IMMUTABLE
    )
    @Suppress("DEPRECATION")
    val button = Notification.Action.Builder(R.drawable.melody_pause, "Stop sharing", stop).build()
    return builder
      .setSmallIcon(applicationInfo.icon)
      .setContentTitle("This is the main phone")
      .setContentText("Your paired devices can play its songs")
      .setContentIntent(open)
      .setOngoing(true)
      .addAction(button)
      .build()
  }

  override fun onDestroy() {
    wake?.release()
    wifi?.release()
    super.onDestroy()
  }
}
