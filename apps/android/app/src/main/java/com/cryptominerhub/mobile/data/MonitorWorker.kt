package com.cryptominerhub.mobile.data

import android.content.Context
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import com.cryptominerhub.mobile.core.Notifier
import java.util.concurrent.TimeUnit

/**
 * Verificação periódica em segundo plano (mínimo de 15 minutos imposto pelo Android).
 * Com o aplicativo aberto, as notificações chegam em tempo real pelo WebSocket.
 */
class MonitorWorker(ctx: Context, params: WorkerParameters) : CoroutineWorker(ctx, params) {
    override suspend fun doWork(): Result {
        val repo = HubRepository.get(applicationContext)
        if (repo.paired.value == null) return Result.success()
        val prefs = repo.store.notifyPrefs()
        val before = repo.store.lastKnownState
        val s = repo.pollOnce()
        if (s == null) {
            if (before == "mining" && !repo.store.offlineNotified && prefs.desktopOffline) {
                repo.store.offlineNotified = true
                Notifier.show(applicationContext, "Computador inacessível", "Não foi possível falar com ${repo.paired.value?.name}. Ele pode estar desligado ou fora da rede.")
            }
            return Result.success()
        }
        repo.store.offlineNotified = false
        if (before != null && before != s.state) {
            val kind = when (s.state) {
                "mining" -> "started"
                "stopped" -> "stopped"
                "error" -> "error"
                "disconnected" -> "pool-disconnected"
                else -> null
            }
            if (kind != null && Notifier.allowed(kind, prefs)) {
                Notifier.show(applicationContext, s.computerName.ifBlank { "CryptoMiner Hub" }, "Situação: ${s.stateLabel}")
            }
        }
        if ("thermal" in s.pauseReasons && prefs.overheat) {
            Notifier.show(applicationContext, "Superaquecimento", "A mineração foi pausada por temperatura alta.")
        }
        repo.store.lastKnownState = s.state
        return Result.success()
    }

    companion object {
        fun schedule(ctx: Context) {
            val req = PeriodicWorkRequestBuilder<MonitorWorker>(15, TimeUnit.MINUTES)
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
                .build()
            WorkManager.getInstance(ctx).enqueueUniquePeriodicWork("hub-monitor", ExistingPeriodicWorkPolicy.KEEP, req)
        }
        fun cancel(ctx: Context) = WorkManager.getInstance(ctx).cancelUniqueWork("hub-monitor")
    }
}
