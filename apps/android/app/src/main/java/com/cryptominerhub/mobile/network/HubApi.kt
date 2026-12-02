package com.cryptominerhub.mobile.network

import com.cryptominerhub.mobile.domain.ApiError
import com.cryptominerhub.mobile.domain.HubJson
import com.cryptominerhub.mobile.domain.PairResponse
import com.cryptominerhub.mobile.domain.SessionResponse
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import java.io.IOException

class HubException(val code: Int, message: String) : Exception(message)

/**
 * Cliente da API do CryptoMiner Hub Desktop (HTTPS com certificate pinning).
 * Tenta cada endereço da rede local recebido no QR Code até um responder.
 */
class HubApi(
    private val hosts: List<String>,
    private val port: Int,
    fingerprint: String,
    private val client: OkHttpClient = pinnedClient(fingerprint),
) {
    @Volatile private var goodHost: String? = null
    private val json = "application/json".toMediaType()

    private fun order(): List<String> = listOfNotNull(goodHost) + hosts.filter { it != goodHost }

    private suspend fun call(method: String, path: String, body: String?, token: String?): String = withContext(Dispatchers.IO) {
        var last: Exception = IOException("Computador inacessível")
        for (h in order()) {
            val url = "https://$h:$port$path"
            val b = Request.Builder().url(url)
            if (token != null) b.header("Authorization", "Bearer $token")
            when (method) {
                "GET" -> b.get()
                "DELETE" -> b.delete()
                else -> b.post((body ?: "{}").toRequestBody(json))
            }
            try {
                client.newCall(b.build()).execute().use { r ->
                    val text = r.body?.string().orEmpty()
                    goodHost = h
                    if (!r.isSuccessful) {
                        val msg = runCatching { HubJson.decodeFromString<ApiError>(text).error }.getOrDefault("").ifBlank { "Erro ${r.code}" }
                        throw HubException(r.code, msg)
                    }
                    return@withContext text
                }
            } catch (e: HubException) {
                throw e
            } catch (e: Exception) {
                last = e
            }
        }
        throw HubException(0, "Não foi possível falar com o computador. Ele está ligado, com o CryptoMiner Hub aberto e na mesma rede? (${last.message})")
    }

    suspend fun pair(code: String, deviceName: String, deviceModel: String): PairResponse {
        val body = buildJsonObject { put("code", code); put("device_name", deviceName); put("device_model", deviceModel) }.toString()
        return HubJson.decodeFromString(call("POST", "/api/devices/pair", body, null))
    }

    suspend fun session(deviceId: String, deviceToken: String): SessionResponse {
        val body = buildJsonObject { put("device_id", deviceId); put("device_token", deviceToken) }.toString()
        return HubJson.decodeFromString(call("POST", "/api/auth/session", body, null))
    }

    suspend fun get(path: String, token: String): String = call("GET", path, null, token)
    suspend fun post(path: String, token: String, body: String? = null): String = call("POST", path, body, token)
    suspend fun delete(path: String, token: String): String = call("DELETE", path, null, token)

    fun openWebSocket(token: String, listener: WebSocketListener): WebSocket {
        val h = goodHost ?: hosts.first()
        val req = Request.Builder().url("wss://$h:$port/api/ws").header("Authorization", "Bearer $token").build()
        return client.newWebSocket(req, listener)
    }
}
