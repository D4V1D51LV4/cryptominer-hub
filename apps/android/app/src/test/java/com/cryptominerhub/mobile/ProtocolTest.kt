package com.cryptominerhub.mobile

import com.cryptominerhub.mobile.domain.HubJson
import com.cryptominerhub.mobile.domain.Snapshot
import com.cryptominerhub.mobile.domain.parseQr
import com.cryptominerhub.mobile.network.HubApi
import com.cryptominerhub.mobile.network.HubException
import com.cryptominerhub.mobile.network.sha256Hex
import kotlinx.coroutines.test.runTest
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.tls.HandshakeCertificates
import okhttp3.tls.HeldCertificate
import org.junit.Assert.*
import org.junit.Test

class ProtocolTest {
    private val fp = "a".repeat(64)

    @Test fun qrValidAndInvalid() {
        val ok = """{"v":1,"app":"cryptominer-hub","name":"PC","hosts":["192.168.0.10"],"port":47831,"fp":"$fp","code":"abcdefghijklmnopqrstuvwx","short":"123456"}"""
        val q = parseQr(ok)
        assertNotNull(q)
        assertEquals("123456", q!!.short)
        assertNull(parseQr(ok.replace("cryptominer-hub", "outro-app")))
        assertNull(parseQr(ok.replace(fp, "zz")))
        assertNull(parseQr("https://example.com"))
    }

    @Test fun snapshotToleratesUnknownFields() {
        val s = HubJson.decodeFromString(Snapshot.serializer(), """{"state":"mining","state_label":"Minerando","novo_campo":1,"stats":{"hashrate_10s":1234.5,"shares_accepted":3}}""")
        assertEquals("mining", s.state)
        assertEquals(1234.5, s.stats!!.hashrate10s!!, 0.0)
    }

    private fun server(cert: HeldCertificate): MockWebServer {
        val sc = HandshakeCertificates.Builder().heldCertificate(cert).build()
        return MockWebServer().apply { useHttps(sc.sslSocketFactory(), false) }
    }

    @Test fun pinnedCertificateAccepted() = runTest {
        val cert = HeldCertificate.Builder().addSubjectAlternativeName("localhost").build()
        val srv = server(cert)
        srv.enqueue(MockResponse().setBody("""{"access_token":"t","expires_in":3600}"""))
        srv.start()
        val api = HubApi(listOf(srv.hostName), srv.port, sha256Hex(cert.certificate.encoded))
        assertEquals("t", api.session("id", "tok").accessToken)
        srv.shutdown()
    }

    @Test fun wrongCertificateRejected() = runTest {
        val cert = HeldCertificate.Builder().addSubjectAlternativeName("localhost").build()
        val srv = server(cert)
        srv.enqueue(MockResponse().setBody("{}"))
        srv.start()
        val api = HubApi(listOf(srv.hostName), srv.port, fp) // impressão digital diferente
        try {
            api.session("id", "tok")
            fail("deveria recusar o certificado")
        } catch (e: HubException) {
            assertEquals(0, e.code)
        }
        srv.shutdown()
    }

    @Test fun apiErrorMessageSurfaced() = runTest {
        val cert = HeldCertificate.Builder().addSubjectAlternativeName("localhost").build()
        val srv = server(cert)
        srv.enqueue(MockResponse().setResponseCode(401).setBody("""{"error":"Aparelho revogado"}"""))
        srv.start()
        val api = HubApi(listOf(srv.hostName), srv.port, sha256Hex(cert.certificate.encoded))
        try {
            api.get("/api/status", "x")
            fail()
        } catch (e: HubException) {
            assertEquals(401, e.code)
            assertEquals("Aparelho revogado", e.message)
        }
        srv.shutdown()
    }
}
