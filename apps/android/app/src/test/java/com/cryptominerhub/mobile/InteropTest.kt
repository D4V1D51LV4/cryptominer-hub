package com.cryptominerhub.mobile

import com.cryptominerhub.mobile.domain.HubJson
import com.cryptominerhub.mobile.domain.Snapshot
import com.cryptominerhub.mobile.domain.parseQr
import com.cryptominerhub.mobile.network.HubApi
import com.cryptominerhub.mobile.network.HubException
import kotlinx.coroutines.runBlocking
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import org.junit.Assert.*
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Teste de interoperabilidade com o servidor Rust REAL (crates/communication, exemplo interop_server).
 * Executado pelo scripts/test.ps1, que define CHM_INTEROP_QR. Ignorado se a variável não existir.
 */
class InteropTest {
    @Test fun pairSessionCommandAndWebSocketAgainstRustServer() = runBlocking {
        val path = System.getenv("CHM_INTEROP_QR")
        assumeTrue("CHM_INTEROP_QR não definido", path != null && File(path).exists())
        val qr = parseQr(File(path!!).readText())
        assertNotNull("QR gerado pelo servidor Rust deve ser válido para o app", qr)
        val api = HubApi(qr!!.hosts, qr.port, qr.fp)

        // pareamento real (o servidor de teste aprova automaticamente)
        val pair = api.pair(qr.code, "Teste JVM", "junit")
        assertEquals(qr.fp, pair.fingerprint)

        // código de uso único
        try { api.pair(qr.code, "Outro", ""); fail("código deveria ser de uso único") } catch (e: HubException) { assertEquals(410, e.code) }

        val s = api.session(pair.deviceId, pair.deviceToken)
        val st = HubJson.decodeFromString(Snapshot.serializer(), api.get("/api/status", s.accessToken))
        assertEquals("stopped", st.state)

        val latch = CountDownLatch(2) // status inicial + evento do comando
        val got = mutableListOf<String>()
        val ws = api.openWebSocket(s.accessToken, object : WebSocketListener() {
            override fun onMessage(webSocket: WebSocket, text: String) { synchronized(got) { got += text }; latch.countDown() }
            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) { fail("WebSocket falhou: ${t.message}") }
        })
        Thread.sleep(500)
        val after = HubJson.decodeFromString(Snapshot.serializer(), api.post("/api/mining/start", s.accessToken))
        assertEquals("mining", after.state)
        assertTrue("mensagens via WebSocket", latch.await(10, TimeUnit.SECONDS))
        assertTrue(got.any { it.contains("\"type\":\"event\"") })
        ws.close(1000, null)

        // aparelho desfaz o próprio pareamento -> acesso negado
        api.delete("/api/devices/${pair.deviceId}", s.accessToken)
        try { api.get("/api/status", s.accessToken); fail("deveria negar após revogação") } catch (e: HubException) { assertEquals(401, e.code) }
    }
}
