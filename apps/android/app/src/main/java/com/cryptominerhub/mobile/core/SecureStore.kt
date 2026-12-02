package com.cryptominerhub.mobile.core

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Computador pareado. O token do aparelho fica cifrado com chave do Android Keystore. */
data class PairedDesktop(
    val name: String,
    val hosts: List<String>,
    val port: Int,
    val fingerprint: String,
    val deviceId: String,
    val deviceToken: String,
)

data class NotifyPrefs(
    val started: Boolean = true,
    val stopped: Boolean = true,
    val poolDisconnected: Boolean = true,
    val desktopOffline: Boolean = true,
    val overheat: Boolean = true,
    val minerError: Boolean = true,
    val hashrateDrop: Boolean = true,
    val update: Boolean = true,
)

class SecureStore(context: Context) {
    private val prefs = context.getSharedPreferences("hub_secure", Context.MODE_PRIVATE)
    private val alias = "cryptominerhub_token_key"

    private fun key(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getEntry(alias, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        gen.init(
            KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build()
        )
        return gen.generateKey()
    }

    private fun encrypt(plain: String): String {
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.ENCRYPT_MODE, key())
        val out = c.iv + c.doFinal(plain.toByteArray())
        return Base64.encodeToString(out, Base64.NO_WRAP)
    }

    private fun decrypt(enc: String): String? = runCatching {
        val all = Base64.decode(enc, Base64.NO_WRAP)
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, all.copyOfRange(0, 12)))
        String(c.doFinal(all.copyOfRange(12, all.size)))
    }.getOrNull()

    fun save(d: PairedDesktop) {
        prefs.edit()
            .putString("name", d.name)
            .putString("hosts", d.hosts.joinToString(","))
            .putInt("port", d.port)
            .putString("fp", d.fingerprint)
            .putString("device_id", d.deviceId)
            .putString("device_token", encrypt(d.deviceToken))
            .apply()
    }

    fun load(): PairedDesktop? {
        val tok = prefs.getString("device_token", null)?.let { decrypt(it) } ?: return null
        return PairedDesktop(
            name = prefs.getString("name", "") ?: "",
            hosts = (prefs.getString("hosts", "") ?: "").split(",").filter { it.isNotBlank() },
            port = prefs.getInt("port", 0),
            fingerprint = prefs.getString("fp", "") ?: "",
            deviceId = prefs.getString("device_id", "") ?: "",
            deviceToken = tok,
        )
    }

    fun clear() {
        prefs.edit().clear().apply()
    }

    fun notifyPrefs(): NotifyPrefs = NotifyPrefs(
        started = prefs.getBoolean("n_started", true),
        stopped = prefs.getBoolean("n_stopped", true),
        poolDisconnected = prefs.getBoolean("n_pool", true),
        desktopOffline = prefs.getBoolean("n_offline", true),
        overheat = prefs.getBoolean("n_heat", true),
        minerError = prefs.getBoolean("n_error", true),
        hashrateDrop = prefs.getBoolean("n_drop", true),
        update = prefs.getBoolean("n_update", true),
    )

    fun saveNotifyPrefs(n: NotifyPrefs) {
        prefs.edit()
            .putBoolean("n_started", n.started).putBoolean("n_stopped", n.stopped).putBoolean("n_pool", n.poolDisconnected)
            .putBoolean("n_offline", n.desktopOffline).putBoolean("n_heat", n.overheat).putBoolean("n_error", n.minerError)
            .putBoolean("n_drop", n.hashrateDrop).putBoolean("n_update", n.update)
            .apply()
    }

    var lastKnownState: String?
        get() = prefs.getString("last_state", null)
        set(v) { prefs.edit().putString("last_state", v).apply() }

    var offlineNotified: Boolean
        get() = prefs.getBoolean("offline_notified", false)
        set(v) { prefs.edit().putBoolean("offline_notified", v).apply() }
}
