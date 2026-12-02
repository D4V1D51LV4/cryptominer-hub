package com.cryptominerhub.mobile.domain

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** JSON tolerante: o desktop pode evoluir sem quebrar o celular. */
val HubJson = Json { ignoreUnknownKeys = true; explicitNulls = false; coerceInputValues = true }

/** Conteúdo do QR Code exibido pelo computador. */
@Serializable
data class QrPayload(
    val v: Int,
    val app: String,
    val name: String,
    val hosts: List<String>,
    val port: Int,
    val fp: String,
    val code: String,
    val short: String = "",
) {
    fun isValid(): Boolean =
        v == 1 && app == "cryptominer-hub" && hosts.isNotEmpty() && port in 1..65535 &&
            fp.length == 64 && fp.all { it.isDigit() || it in 'a'..'f' } && code.length >= 16
}

fun parseQr(text: String): QrPayload? = runCatching { HubJson.decodeFromString<QrPayload>(text) }.getOrNull()?.takeIf { it.isValid() }

@Serializable data class PairResponse(@SerialName("device_id") val deviceId: String, @SerialName("device_token") val deviceToken: String, @SerialName("desktop_name") val desktopName: String, val fingerprint: String)
@Serializable data class SessionResponse(@SerialName("access_token") val accessToken: String, @SerialName("expires_in") val expiresIn: Long)
@Serializable data class ApiError(val error: String = "")

@Serializable
data class Stats(
    @SerialName("hashrate_10s") val hashrate10s: Double? = null,
    @SerialName("hashrate_60s") val hashrate60s: Double? = null,
    @SerialName("hashrate_session_avg") val hashrateAvg: Double? = null,
    @SerialName("hashrate_max") val hashrateMax: Double? = null,
    @SerialName("shares_accepted") val sharesAccepted: Long = 0,
    @SerialName("shares_rejected") val sharesRejected: Long = 0,
    @SerialName("miner_uptime_s") val uptime: Long = 0,
    @SerialName("pool_uptime_s") val poolUptime: Long = 0,
    val pool: String? = null,
)

@Serializable data class TempReading(val celsius: Double? = null, val source: String? = null)
@Serializable data class GpuLive(val name: String = "", @SerialName("usage_percent") val usage: Double? = null, @SerialName("temperature_c") val temp: Double? = null)
@Serializable data class Power(@SerialName("on_battery") val onBattery: Boolean? = null, @SerialName("battery_percent") val percent: Int? = null)

@Serializable
data class SystemSample(
    @SerialName("cpu_usage_percent") val cpu: Double = 0.0,
    @SerialName("memory_used_mb") val memUsed: Long = 0,
    @SerialName("memory_total_mb") val memTotal: Long = 0,
    @SerialName("cpu_temperature") val cpuTemp: TempReading = TempReading(),
    val gpus: List<GpuLive> = emptyList(),
    val power: Power = Power(),
)

@Serializable
data class RunInfo(
    @SerialName("miner_name") val minerName: String = "",
    val version: String = "",
    val pid: Long = 0,
    val symbol: String = "",
    val algorithm: String = "",
    @SerialName("pool_name") val poolName: String = "",
    @SerialName("pool_url") val poolUrl: String = "",
    val worker: String = "",
    val profile: String = "",
)

@Serializable
data class Thermal(
    @SerialName("sensor_available") val sensorAvailable: Boolean = false,
    @SerialName("pause_at_c") val pauseAt: Double? = null,
    val message: String = "",
)

@Serializable
data class Estimate(
    @SerialName("coin_per_day") val coinPerDay: Double = 0.0,
    val symbol: String = "XMR",
    val currency: String = "BRL",
    @SerialName("fiat_per_day") val fiatPerDay: Double? = null,
    @SerialName("energy_cost_day") val energyCostDay: Double? = null,
    @SerialName("result_day") val resultDay: Double? = null,
    val note: String = "",
    val stale: Boolean = false,
)

@Serializable
data class Snapshot(
    val state: String = "stopped",
    @SerialName("state_label") val stateLabel: String = "Mineração parada",
    @SerialName("pause_reasons") val pauseReasons: List<String> = emptyList(),
    @SerialName("last_error") val lastError: String? = null,
    val run: RunInfo? = null,
    val stats: Stats? = null,
    val system: SystemSample? = null,
    val thermal: Thermal = Thermal(),
    val estimate: Estimate? = null,
    @SerialName("computer_name") val computerName: String = "",
    @SerialName("updated_at") val updatedAt: String = "",
)

@Serializable
data class Bucket(val period: String, @SerialName("avg_hashrate") val avgHashrate: Double? = null, @SerialName("avg_cpu_temp") val avgTemp: Double? = null, @SerialName("avg_cpu_usage") val avgCpu: Double? = null, val samples: Long = 0)

@Serializable
data class SessionRecord(
    val id: Long,
    @SerialName("started_at") val startedAt: String,
    @SerialName("ended_at") val endedAt: String? = null,
    @SerialName("pool_host") val poolHost: String = "",
    @SerialName("avg_hashrate") val avgHashrate: Double? = null,
    @SerialName("shares_accepted") val sharesAccepted: Long = 0,
    @SerialName("estimated_coin") val estimatedCoin: Double? = null,
    @SerialName("end_reason") val endReason: String? = null,
)

@Serializable data class Payment(val ts: String, val amount: Double, @SerialName("pool_id") val poolId: String = "")
@Serializable data class EventRecord(val ts: String, val level: String, val kind: String, val message: String)

@Serializable
data class History(
    val hourly: List<Bucket> = emptyList(),
    val daily: List<Bucket> = emptyList(),
    val sessions: List<SessionRecord> = emptyList(),
    val payments: List<Payment> = emptyList(),
    val events: List<EventRecord> = emptyList(),
)

@Serializable data class WsMessage(val type: String)
