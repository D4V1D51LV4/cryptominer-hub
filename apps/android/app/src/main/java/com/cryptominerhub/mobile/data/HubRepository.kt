package com.cryptominerhub.mobile.data

import android.content.Context
import android.os.Build
import com.cryptominerhub.mobile.core.Notifier
import com.cryptominerhub.mobile.core.PairedDesktop
import com.cryptominerhub.mobile.core.SecureStore
import com.cryptominerhub.mobile.domain.History
import com.cryptominerhub.mobile.domain.HubJson
import com.cryptominerhub.mobile.domain.QrPayload
import com.cryptominerhub.mobile.domain.Snapshot
import com.cryptominerhub.mobile.network.HubApi
import com.cryptominerhub.mobile.network.HubException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener

enum class Conn { NotPaired, Connecting, Online, Offline, Revoked }

data class Point(val t: Long, val hashrate: Double?, val temp: Double?, val cpu: Double?)

class HubRepository private constructor(private val ctx: Context) {
    companion object {
        @Volatile private var inst: HubRepository? = null
        fun get(ctx: Context): HubRepository = inst ?: synchronized(this) { inst ?: HubRepository(ctx.applicationContext).also { inst = it } }
    }

    val store = SecureStore(ctx)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var api: HubApi? = null
    private var access: String? = null
    private val tokenLock = Mutex()
    private var ws: WebSocket? = null
    private var loop: Job? = null

    private val _paired = MutableStateFlow(store.load())
    val paired: StateFlow<PairedDesktop?> = _paired
    private val _conn = MutableStateFlow(if (store.load() == null) Conn.NotPaired else Conn.Connecting)
    val conn: StateFlow<Conn> = _conn
    private val _snap = MutableStateFlow<Snapshot?>(null)
    val snapshot: StateFlow<Snapshot?> = _snap
    private val _points = MutableStateFlow<List<Point>>(emptyList())
    val points: StateFlow<List<Point>> = _points
    private val _history = MutableStateFlow<History?>(null)
    val history: StateFlow<History?> = _history
    private val _error = MutableStateFlow<String?>(null)
    val error: StateFlow<String?> = _error

    private fun apiFor(d: PairedDesktop) = api ?: HubApi(d.hosts, d.port, d.fingerprint).also { api = it }

    fun deviceName(): String = "${Build.MANUFACTURER} ${Build.MODEL}".trim()

    /** Pareamento: envia o código do QR e aguarda a confirmação feita no computador. */
    suspend fun pair(qr: QrPayload): Result<Unit> = runCatching {
        val a = HubApi(qr.hosts, qr.port, qr.fp)
        val r = a.pair(qr.code, deviceName(), Build.MODEL ?: "")
        require(r.fingerprint.equals(qr.fp, ignoreCase = true)) { "Impressão digital divergente." }
        val d = PairedDesktop(r.desktopName, qr.hosts, qr.port, qr.fp, r.deviceId, r.deviceToken)
        store.save(d)
        api = a
        access = null
        _paired.value = d
        start()
    }

    private suspend fun token(force: Boolean = false): String = tokenLock.withLock {
        val d = _paired.value ?: throw HubException(401, "não pareado")
        if (!force) access?.let { return it }
        val s = apiFor(d).session(d.deviceId, d.deviceToken)
        access = s.accessToken
        s.accessToken
    }

    /** Chamada autenticada com renovação automática do token de sessão. */
    private suspend fun <T> authed(block: suspend (HubApi, String) -> T): T {
        val d = _paired.value ?: throw HubException(401, "não pareado")
        val a = apiFor(d)
        return try {
            block(a, token())
        } catch (e: HubException) {
            if (e.code == 401) {
                try {
                    block(a, token(force = true))
                } catch (e2: HubException) {
                    if (e2.code == 401) markRevoked()
                    throw e2
                }
            } else throw e
        }
    }

    private fun markRevoked() {
        _conn.value = Conn.Revoked
        _error.value = "Este celular foi desconectado no computador. Faça o pareamento novamente."
    }

    fun start() {
        if (_paired.value == null) { _conn.value = Conn.NotPaired; return }
        if (loop?.isActive == true) return
        loop = scope.launch {
            var backoff = 2000L
            while (_paired.value != null && _conn.value != Conn.Revoked) {
                if (_conn.value != Conn.Online) {
                    try {
                        _conn.value = Conn.Connecting
                        val text = authed { a, t -> a.get("/api/status", t) }
                        onSnapshot(HubJson.decodeFromString(Snapshot.serializer(), text))
                        openWs()
                        backoff = 2000L
                    } catch (e: Exception) {
                        if (_conn.value != Conn.Revoked) setOffline(e.message)
                        delay(backoff)
                        backoff = (backoff * 2).coerceAtMost(30_000L)
                        continue
                    }
                }
                delay(5000)
            }
        }
    }

    fun stop() {
        loop?.cancel(); loop = null
        ws?.close(1000, null); ws = null
        if (_paired.value != null && _conn.value == Conn.Online) _conn.value = Conn.Connecting
    }

    private suspend fun openWs() {
        val d = _paired.value ?: return
        val t = token()
        ws?.cancel()
        ws = apiFor(d).openWebSocket(t, object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                _conn.value = Conn.Online
                _error.value = null
                store.offlineNotified = false
            }
            override fun onMessage(webSocket: WebSocket, text: String) = handleWs(text)
            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                if (response?.code == 401) access = null
                setOffline(t.message)
            }
            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) = setOffline("conexão encerrada")
        })
        _conn.value = Conn.Online
    }

    private fun setOffline(msg: String?) {
        val wasOnline = _conn.value == Conn.Online
        _conn.value = Conn.Offline
        _error.value = msg
        if (wasOnline && !store.offlineNotified && Notifier.allowed("desktop-offline", store.notifyPrefs())) {
            store.offlineNotified = true
            Notifier.show(ctx, "Computador desconectado", "O CryptoMiner Hub Mobile perdeu a conexão com ${_paired.value?.name ?: "o computador"}. Se o computador estiver desligado, não é possível controlar a mineração.")
        }
    }

    private fun handleWs(text: String) {
        val obj = runCatching { HubJson.parseToJsonElement(text).jsonObject }.getOrNull() ?: return
        val type = obj["type"]?.jsonPrimitive?.contentOrNull
        val data = obj["data"] ?: return
        when (type) {
            "snapshot", "status" -> runCatching { onSnapshot(HubJson.decodeFromJsonElement(Snapshot.serializer(), data)) }
            "event" -> {
                val o = data.jsonObject
                val kind = o["kind"]?.jsonPrimitive?.contentOrNull ?: return
                val msg = o["message"]?.jsonPrimitive?.contentOrNull ?: return
                if (Notifier.allowed(kind, store.notifyPrefs())) Notifier.show(ctx, _paired.value?.name ?: "CryptoMiner Hub", msg)
            }
        }
    }

    private fun onSnapshot(s: Snapshot) {
        _snap.value = s
        store.lastKnownState = s.state
        if (s.state == "mining" || s.stats?.hashrate10s != null) {
            val p = Point(System.currentTimeMillis(), s.stats?.hashrate10s, s.system?.cpuTemp?.celsius, s.system?.cpu)
            _points.value = (_points.value + p).takeLast(240)
        }
    }

    suspend fun command(action: String): Result<Unit> = runCatching {
        val text = authed { a, t -> a.post("/api/mining/$action", t) }
        runCatching { onSnapshot(HubJson.decodeFromString(Snapshot.serializer(), text)) }
        Unit
    }.onFailure { _error.value = it.message }

    suspend fun setProfile(p: String): Result<Unit> = runCatching {
        val body = buildJsonObject { put("profile", p) }.toString()
        authed { a, t -> a.post("/api/mining/profile", t, body) }
        Unit
    }.onFailure { _error.value = it.message }

    suspend fun loadHistory(days: Int): Result<Unit> = runCatching {
        val text = authed { a, t -> a.get("/api/mining/history?days=$days", t) }
        _history.value = HubJson.decodeFromString(History.serializer(), text)
    }.onFailure { _error.value = it.message }

    suspend fun settingsJson(): Result<String> = runCatching { authed { a, t -> a.get("/api/settings", t) } }

    /** Desfaz o pareamento: avisa o computador (se acessível) e apaga os dados locais. */
    suspend fun unpair() {
        val d = _paired.value
        if (d != null) runCatching { authed { a, t -> a.delete("/api/devices/${d.deviceId}", t) } }
        stop()
        store.clear()
        api = null; access = null
        _paired.value = null
        _snap.value = null
        _points.value = emptyList()
        _conn.value = Conn.NotPaired
    }

    /** Usado pelo verificador periódico em segundo plano. */
    suspend fun pollOnce(): Snapshot? = runCatching {
        HubJson.decodeFromString(Snapshot.serializer(), authed { a, t -> a.get("/api/status", t) })
    }.getOrNull()

    fun clearError() { _error.value = null }
}
