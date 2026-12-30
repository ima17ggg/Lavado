package com.lavado.trabajador.data

import android.content.Context

object ServerPrefs {
    private const val PREFS_NAME = "lavado_worker_prefs"
    private const val KEY_SERVER_URL = "server_url"
    private const val KEY_API_KEY = "worker_api_key"
    private const val DEFAULT_URL = "http://192.168.1.100:3000"

    fun getServerUrl(context: Context): String {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        return (prefs.getString(KEY_SERVER_URL, DEFAULT_URL) ?: DEFAULT_URL)
            .trim()
            .trimEnd('/')
    }

    fun setServerUrl(context: Context, url: String) {
        val clean = url.trim().trimEnd('/')
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putString(KEY_SERVER_URL, if (clean.isEmpty()) DEFAULT_URL else clean)
            .apply()
    }

    fun getWorkerApiKey(context: Context): String {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        return (prefs.getString(KEY_API_KEY, "") ?: "").trim()
    }

    fun setWorkerApiKey(context: Context, apiKey: String) {
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putString(KEY_API_KEY, apiKey.trim())
            .apply()
    }
}