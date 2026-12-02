package com.cryptominerhub.mobile.core

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import com.cryptominerhub.mobile.MainActivity
import com.cryptominerhub.mobile.R

object Notifier {
    private const val CHANNEL = "mining_alerts"

    fun ensureChannel(ctx: Context) {
        val nm = ctx.getSystemService(NotificationManager::class.java)
        val ch = NotificationChannel(CHANNEL, ctx.getString(R.string.channel_alerts), NotificationManager.IMPORTANCE_DEFAULT)
        ch.description = ctx.getString(R.string.channel_alerts_desc)
        nm.createNotificationChannel(ch)
    }

    fun show(ctx: Context, title: String, text: String) {
        if (Build.VERSION.SDK_INT >= 33 &&
            ContextCompat.checkSelfPermission(ctx, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) return
        ensureChannel(ctx)
        val pi = PendingIntent.getActivity(ctx, 0, Intent(ctx, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val n = NotificationCompat.Builder(ctx, CHANNEL)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle(title)
            .setContentText(text)
            .setStyle(NotificationCompat.BigTextStyle().bigText(text))
            .setContentIntent(pi)
            .setAutoCancel(true)
            .build()
        runCatching { NotificationManagerCompat.from(ctx).notify((title + text).hashCode(), n) }
    }

    /** Decide se um evento do desktop deve virar notificação, conforme preferências. */
    fun allowed(kind: String, p: NotifyPrefs): Boolean = when (kind) {
        "started" -> p.started
        "stopped" -> p.stopped
        "pool-disconnected" -> p.poolDisconnected
        "overheat" -> p.overheat
        "crashed", "error" -> p.minerError
        "hashrate-drop" -> p.hashrateDrop
        "desktop-offline" -> p.desktopOffline
        "update" -> p.update
        else -> false
    }
}
