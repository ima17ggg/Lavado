package com.lavado.trabajador.data

import android.content.Context
import android.content.SharedPreferences
import android.util.Base64
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import com.lavado.trabajador.BuildConfig
import org.json.JSONObject
import java.security.MessageDigest
import java.security.SecureRandom

object ServerPrefs {
    private const val LEGACY_PLAIN_PREFS = "lavado_worker_prefs"
    private const val SECURE_PREFS_NAME = "lavado_secure_prefs_v2"

    private const val KEY_SERVER_URL = "server_url"
    private const val KEY_API_KEY = "worker_api_key"
    private const val KEY_DEVICE_ID = "device_id"
    private const val KEY_DEVICE_NAME = "device_name"

    private const val KEY_PIN_SALT = "supervisor_pin_salt"
    private const val KEY_PIN_HASH = "supervisor_pin_hash"
    private const val KEY_PIN_FAILS = "supervisor_pin_fails"
    private const val KEY_PIN_LOCK_UNTIL = "supervisor_pin_lock_until"

    private const val FALLBACK_HTTPS_URL = "https://192.168.1.100:8443"

    @Volatile
    private var cachedPrefs: SharedPreferences? = null

    private fun securePrefs(context: Context): SharedPreferences {
        cachedPrefs?.let { return it }
        return synchronized(this) {
            cachedPrefs ?: run {
                val appCtx = context.applicationContext
                // Eliminar cualquier archivo antiguo en texto plano de versiones previas
                runCatching { appCtx.deleteSharedPreferences(LEGACY_PLAIN_PREFS) }

                val masterKey = MasterKey.Builder(appCtx)
                    .setKeyScheme(MasterKey.KeyScheme.AES256_GCM)
                    .build()

                EncryptedSharedPreferences.create(
                    appCtx,
                    SECURE_PREFS_NAME,
                    masterKey,
                    EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
                    EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM
                ).also { cachedPrefs = it }
            }
        }
    }

    private val defaultHttpsUrl: String
        get() {
            val raw = BuildConfig.DEFAULT_SERVER_URL.trim().trimEnd('/')
            return if (raw.startsWith("https://", ignoreCase = true)) raw else FALLBACK_HTTPS_URL
        }

    fun getServerUrl(context: Context): String {
        val stored = securePrefs(context).getString(KEY_SERVER_URL, null)?.trim()?.trimEnd('/')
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
        securePrefs(context)
            .edit()
            .putString(KEY_SERVER_URL, clean)
            .apply()
        return true
    }

    fun getWorkerApiKey(context: Context): String {
        return (securePrefs(context).getString(KEY_API_KEY, "") ?: "").trim()
    }

    fun getDeviceName(context: Context): String? {
        return securePrefs(context).getString(KEY_DEVICE_NAME, null)?.takeIf { it.isNotBlank() }
    }

    fun isDeviceEnrolled(context: Context): Boolean {
        val key = getWorkerApiKey(context)
        return key.startsWith("wdev_") && key.length >= 32
    }

    /** C3: Procesa el código QR generado desde la app iOS del encargado y guarda la llave en Android Keystore. */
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

            val editor = securePrefs(context).edit()
                .putString(KEY_API_KEY, apiKey)
                .putString(KEY_DEVICE_ID, deviceId)
                .putString(KEY_DEVICE_NAME, deviceName)

            if (qrUrl.startsWith("https://", ignoreCase = true)) {
                editor.putString(KEY_SERVER_URL, qrUrl)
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
        val prefs = securePrefs(context)
        return !prefs.getString(KEY_PIN_HASH, null).isNullOrEmpty()
            && !prefs.getString(KEY_PIN_SALT, null).isNullOrEmpty()
    }

    fun setSupervisorPin(context: Context, pin: String): Boolean {
        val clean = pin.trim()
        if (clean.length !in 4..8 || !clean.all { it.isDigit() }) {
            return false
        }
        val salt = ByteArray(16).also { SecureRandom().nextBytes(it) }
        val hash = hashPin(clean, salt)
        securePrefs(context)
            .edit()
            .putString(KEY_PIN_SALT, Base64.encodeToString(salt, Base64.NO_WRAP))
            .putString(KEY_PIN_HASH, Base64.encodeToString(hash, Base64.NO_WRAP))
            .putInt(KEY_PIN_FAILS, 0)
            .putLong(KEY_PIN_LOCK_UNTIL, 0L)
            .apply()
        return true
    }

    fun getPinLockRemainingSeconds(context: Context): Long {
        val until = securePrefs(context).getLong(KEY_PIN_LOCK_UNTIL, 0L)
        val diff = until - System.currentTimeMillis()
        return if (diff > 0L) (diff / 1000L) + 1L else 0L
    }

    fun verifySupervisorPin(context: Context, candidatePin: String): Boolean {
        if (getPinLockRemainingSeconds(context) > 0L) return false

        val prefs = securePrefs(context)
        val saltB64 = prefs.getString(KEY_PIN_SALT, null) ?: return false
        val hashB64 = prefs.getString(KEY_PIN_HASH, null) ?: return false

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
