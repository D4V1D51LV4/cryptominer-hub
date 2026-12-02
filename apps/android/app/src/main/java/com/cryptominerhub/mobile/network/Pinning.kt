package com.cryptominerhub.mobile.network

import okhttp3.OkHttpClient
import java.security.MessageDigest
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import java.util.concurrent.TimeUnit
import javax.net.ssl.SSLContext
import javax.net.ssl.X509TrustManager

fun sha256Hex(bytes: ByteArray): String =
    MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }

/**
 * Confia SOMENTE no certificado cuja impressão digital SHA-256 foi recebida no QR Code.
 * Qualquer outro certificado (inclusive de autoridades públicas) é recusado.
 */
class PinnedTrustManager(private val expectedFingerprint: String) : X509TrustManager {
    override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) =
        throw CertificateException("não utilizado")

    override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) {
        val leaf = chain?.firstOrNull() ?: throw CertificateException("sem certificado")
        val fp = sha256Hex(leaf.encoded)
        if (!MessageDigest.isEqual(fp.toByteArray(), expectedFingerprint.lowercase().toByteArray())) {
            throw CertificateException("Certificado do computador não confere com o pareamento.")
        }
        leaf.checkValidity()
    }

    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
}

fun pinnedClient(fingerprint: String): OkHttpClient {
    val tm = PinnedTrustManager(fingerprint)
    val ctx = SSLContext.getInstance("TLS").apply { init(null, arrayOf(tm), null) }
    return OkHttpClient.Builder()
        .sslSocketFactory(ctx.socketFactory, tm)
        // O certificado é autoassinado para um IP da rede local: a verificação de nome
        // é substituída pela verificação da impressão digital, que é mais forte.
        .hostnameVerifier { _, _ -> true }
        .connectTimeout(5, TimeUnit.SECONDS)
        .readTimeout(130, TimeUnit.SECONDS) // pareamento aguarda confirmação no PC
        .pingInterval(20, TimeUnit.SECONDS)
        .build()
}
