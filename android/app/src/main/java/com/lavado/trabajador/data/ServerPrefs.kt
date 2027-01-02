package com.lavado.trabajador.data

import android.content.Context
import android.content.SharedPreferences
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import com.lavado.trabajador.BuildConfig
import org.json.JSONObject
import java.security.KeyStore
import java.security.MessageDigest
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Almacenamiento cifrado respaldado directamente por hardware en `AndroidKeyStore` (AES-256-GCM),
 * sin depender de la librería obsoleta `androidx.security:security-crypto`.
 */
object ServerPrefs {
    private const val LEGACY_PLAIN_PREFS = "lavado_worker_prefs"
    private const val LEGACY_TINK_PREFS = "lavado_secure_prefs_v2"
    private const val KEYSTORE_PREFS_NAME = "lavado_keystore_prefs_v3"
    private const val KEYSTORE_ALIAS = "lavado_aes256_gcm_master_v3"

    private const val KEY_SERVER_URL = "server_url"
    private const val KEY_API_KEY = "worker_api_key"
    private const val KEY_DEVICE_ID = "device_id"
    private const val KEY_DEVICE_NAME = "device_name"

    private const val KEY_PIN_SALT = "supervisor_pin_salt"
    private const val KEY_PIN_HASH = "supervisor_pin_hash"
    private const val KEY_PIN_FAILS = "supervisor_pin_fails"
    private const val KEY_PIN_LOCK_UNTIL = "supervisor_pin_lock_until"

    private const val FALLBACK_HTTPS_URL = "https://192.168.1.100:8443"
    private const val GCM_TAG_BITS = 128

    @Volatile
    private var cachedPrefs: SharedPreferences? = null

    private fun rawPrefs(context: Context): SharedPreferences {
        cachedPrefs?.let { return it }
        return synchronized(this) {
            cachedPrefs ?: run {
                val appCtx = context.applicationContext
                try {
                    appCtx.deleteSharedPreferences(LEGACY_PLAIN_PREFS)
                    appCtx.deleteSharedPreferences(LEGACY_TINK_PREFS)
                } catch (_: Exception) {
                }
                appCtx.getSharedPreferences(KEYSTORE_PREFS_NAME, Context.MODE_PRIVATE)
                    .also { cachedPrefs = it }
            }
        }
    }

    private fun getOrCreateHardwareKey(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getEntry(KEYSTORE_ALIAS, null) as? KeyStore.SecretKeyEntry)?.secretKey?.let {
            return it
        }

        val keyGenerator = KeyGenerator.getInstance(
            KeyProperties.KEY_ALGORITHM_AES,
            "AndroidKeyStore"
        )
        val spec = KeyGenParameterSpec.Builder(
            KEYSTORE_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()

        keyGenerator.init(spec)
        return keyGenerator.generateKey()
    }

    private fun encryptValue(plainText: String): String {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, getOrCreateHardwareKey())
        val ivB64 = Base64.encodeToString(cipher.iv, Base64.NO_WRAP)
        val ctB64 = Base64.encodeToString(
            cipher.doFinal(plainText.toByteArray(Charsets.UTF_8)),
            Base64.NO_WRAP
        )
        return "$ivB64:$ctB64"
    }

    private fun decryptValue(packed: String?): String? {
        if (packed.isNullOrEmpty()) return null
        val parts = packed.split(':', limit = 2)
        if (parts.size != 2) return null
        return try {
            val iv = Base64.decode(parts[0], Base64.NO_WRAP)
            val ct = Base64.decode(parts[1], Base64.NO_WRAP)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(
                Cipher.DECRYPT_MODE,
                getOrCreateHardwareKey(),
                GCMParameterSpec(GCM_TAG_BITS, iv)
            )
            String(cipher.doFinal(ct), Charsets.UTF_8)
        } catch (_: Exception) {
            null
        }
    }

    private fun putEncrypted(prefs: SharedPreferences, key: String, value: String) {
        prefs.edit().putString(key, encryptValue(value)).apply()
    }

    private fun getDecrypted(prefs: SharedPreferences, key: String): String? {
        return decryptValue(prefs.getString(key, null))
    }

    private val defaultHttpsUrl: String
        get() {
            val raw = BuildConfig.DEFAULT_SERVER_URL.trim().trimEnd('/')
            return if (raw.startsWith("https://", ignoreCase = true)) raw else FALLBACK_HTTPS_URL
        }

    fun getServerUrl(context: Context): String {
        val stored = getDecrypted(rawPrefs(context), KEY_SERVER_URL)?.trim()?.trimEnd('/')
        return if (!stored.isNullOrEmpty() && stored.startsWith("https://", ignoreCase = true)) {
            stored
        } else {
            defaultHttpsUrl
        }
    }

    fun setServerUrl(context: Context, url: String): Boolean {
        val clean = url.trim().trimEnd('/')
        if (!clean.startsWith("https://", ignoreCase = true)) {
            return false
        }
        putEncrypted(rawPrefs(context), KEY_SERVER_URL, clean)
        return true
    }

    fun getWorkerApiKey(context: Context): String {
        return (getDecrypted(rawPrefs(context), KEY_API_KEY) ?: "").trim()
    }

    fun getDeviceName(context: Context): String? {
        return getDecrypted(rawPrefs(context), KEY_DEVICE_NAME)?.takeIf { it.isNotBlank() }
    }

    fun isDeviceEnrolled(context: Context): Boolean {
        val key = getWorkerApiKey(context)
        return key.startsWith("wdev_") && key.length >= 32
    }

    /** C3: Procesa el código QR generado desde la app iOS del encargado y cifra la llave con AndroidKeyStore. */
    fun applyQrPairingPayload(context: Context, rawQrJson: String): Result<String> {
        return runCatching {
            val obj = JSONObject(rawQrJson.trim())
            val apiKey = obj.optString("api_key", "").trim()
            val deviceId = obj.optString("device_id", "").trim()
            val deviceName = obj.optString("device_name", "Celular vinculado").trim()
            val qrUrl = obj.optString("url", "").trim().trimEnd('/')

            require(apiKey.startsWith("wdev_") && apiKey.length >= 32) {
                "El código QR no contiene una llave de dispositivo válida"
            }

            val prefs = rawPrefs(context)
            val editor = prefs.edit()
                .putString(KEY_API_KEY, encryptValue(apiKey))
                .putString(KEY_DEVICE_ID, encryptValue(deviceId))
                .putString(KEY_DEVICE_NAME, encryptValue(deviceName))

            if (qrUrl.startsWith("https://", ignoreCase = true)) {
                editor.putString(KEY_SERVER_URL, encryptValue(qrUrl))
            } else if (qrUrl.isNotEmpty()) {
                throw IllegalArgumentException("El código QR debe especificar una dirección https://")
            }

            editor.apply()
            deviceName
        }
    }

    // ========================================================================
    // A4: PIN de Supervisor (protege URL y vinculación contra acceso físico)
    // ========================================================================

    fun hasSupervisorPin(context: Context): Boolean {
        val prefs = rawPrefs(context)
        return !getDecrypted(prefs, KEY_PIN_HASH).isNullOrEmpty()
            && !getDecrypted(prefs, KEY_PIN_SALT).isNullOrEmpty()
    }

    fun setSupervisorPin(context: Context, pin: String): Boolean {
        val clean = pin.trim()
        if (clean.length !in 4..8 || !clean.all { it.isDigit() }) {
            return false
        }
        val salt = ByteArray(16).also { SecureRandom().nextBytes(it) }
        val hash = hashPin(clean, salt)
        rawPrefs(context)
            .edit()
            .putString(KEY_PIN_SALT, encryptValue(Base64.encodeToString(salt, Base64.NO_WRAP)))
            .putString(KEY_PIN_HASH, encryptValue(Base64.encodeToString(hash, Base64.NO_WRAP)))
            .putInt(KEY_PIN_FAILS, 0)
            .putLong(KEY_PIN_LOCK_UNTIL, 0L)
            .apply()
        return true
    }

    fun getPinLockRemainingSeconds(context: Context): Long {
        val until = rawPrefs(context).getLong(KEY_PIN_LOCK_UNTIL, 0L)
        val diff = until - System.currentTimeMillis()
        return if (diff > 0L) (diff / 1000L) + 1L else 0L
    }

    fun verifySupervisorPin(context: Context, candidatePin: String): Boolean {
        if (getPinLockRemainingSeconds(context) > 0L) return false

        val prefs = rawPrefs(context)
        val saltB64 = getDecrypted(prefs, KEY_PIN_SALT) ?: return false
        val hashB64 = getDecrypted(prefs, KEY_PIN_HASH) ?: return false

        val salt = Base64.decode(saltB64, Base64.NO_WRAP)
        val expected = Base64.decode(hashB64, Base64.NO_WRAP)
        val actual = hashPin(candidatePin.trim(), salt)

        return if (MessageDigest.isEqual(actual, expected)) {
            prefs.edit()
                .putInt(KEY_PIN_FAILS, 0)
                .putLong(KEY_PIN_LOCK_UNTIL, 0L)
                .apply()
            true
        } else {
            val fails = prefs.getInt(KEY_PIN_FAILS, 0) + 1
            val editor = prefs.edit().putInt(KEY_PIN_FAILS, fails)
            if (fails >= 5) {
                editor.putLong(KEY_PIN_LOCK_UNTIL, System.currentTimeMillis() + 60_000L)
                editor.putInt(KEY_PIN_FAILS, 0)
            }
            editor.apply()
            false
        }
    }

    private fun hashPin(pin: String, salt: ByteArray): ByteArray {
        val md = MessageDigest.getInstance("SHA-256")
        md.update(salt)
        return md.digest(pin.toByteArray(Charsets.UTF_8))
    }
}
