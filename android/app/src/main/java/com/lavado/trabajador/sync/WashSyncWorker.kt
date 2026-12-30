package com.lavado.trabajador.sync

import android.content.Context
import android.util.Log
import androidx.work.BackoffPolicy
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import com.lavado.trabajador.data.LocalWashEntity
import com.lavado.trabajador.data.ServerPrefs
import com.lavado.trabajador.data.WashDatabase
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.MultipartBody
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.asRequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONObject
import java.io.File
import java.util.concurrent.TimeUnit

class WashSyncWorker(
    appContext: Context,
    params: WorkerParameters
) : CoroutineWorker(appContext, params) {

    override suspend fun doWork(): Result = withContext(Dispatchers.IO) {
        val baseUrl = ServerPrefs.getServerUrl(applicationContext)
        val apiKey = ServerPrefs.getWorkerApiKey(applicationContext)
        val dao = WashDatabase.get(applicationContext).washDao()

        try {
            // 1. Subir registros de camiones pendientes (Antes o Después)
            for (wash in dao.getUnsyncedWashes()) {
                syncWashMetadata(baseUrl, apiKey, wash)
                dao.markWashSynced(wash.id)
            }

            // 2. Subir fotografías pendientes almacenadas en el teléfono
            for (photo in dao.getUnsyncedPhotos()) {
                // Garantizar que el camión padre ya exista en SQL Server antes de subir su foto
                dao.getWashById(photo.washId)?.let { parent ->
                    if (!parent.metadataSynced) {
                        syncWashMetadata(baseUrl, apiKey, parent)
                        dao.markWashSynced(parent.id)
                    }
                }

                val file = File(photo.localPath)
                if (!file.exists()) {
                    dao.markPhotoUploaded(photo.id)
                    continue
                }

                val multipartBody = MultipartBody.Builder()
                    .setType(MultipartBody.FORM)
                    .addFormDataPart("photo_id", photo.id)
                    .addFormDataPart("stage", photo.stage)
                    .addFormDataPart(
                        "file",
                        file.name,
                        file.asRequestBody("image/jpeg".toMediaType())
                    )
                    .build()

                val reqBuilder = Request.Builder()
                    .url("$baseUrl/api/worker/washes/${photo.washId}/photos")
                    .post(multipartBody)

                if (apiKey.isNotEmpty()) {
                    reqBuilder.header("X-Worker-Api-Key", apiKey)
                }

                httpClient.newCall(reqBuilder.build()).execute().use { resp ->
                    if (!resp.isSuccessful) {
                        Log.w(TAG, "Fallo al subir foto ${photo.id}: HTTP ${resp.code}")
                        return@withContext Result.retry()
                    }
                }

                dao.markPhotoUploaded(photo.id)
            }

            Result.success()
        } catch (e: Exception) {
            Log.w(TAG, "Sin conexión o servidor no disponible, se reintentará: ${e.message}")
            Result.retry()
        }
    }

    private fun syncWashMetadata(baseUrl: String, apiKey: String, wash: LocalWashEntity) {
        val payload = JSONObject().apply {
            put("truck_number", wash.truckNumber)
            put("interior_wash", wash.interiorWash)
            put("status", wash.status)
            put("created_at", wash.createdAtIso)
            if (wash.completedAtIso != null) {
                put("completed_at", wash.completedAtIso)
            }
        }

        val reqBuilder = Request.Builder()
            .url("$baseUrl/api/worker/washes/${wash.id}")
            .put(payload.toString().toRequestBody("application/json".toMediaType()))

        if (apiKey.isNotEmpty()) {
            reqBuilder.header("X-Worker-Api-Key", apiKey)
        }

        httpClient.newCall(reqBuilder.build()).execute().use { resp ->
            if (!resp.isSuccessful) {
                throw RuntimeException("HTTP ${resp.code} al sincronizar camión ${wash.truckNumber}")
            }
        }
    }

    companion object {
        private const val TAG = "WashSyncWorker"
        private const val UNIQUE_WORK_NAME = "lavado_offline_sync"

        private val httpClient = OkHttpClient.Builder()
            .connectTimeout(15, TimeUnit.SECONDS)
            .writeTimeout(60, TimeUnit.SECONDS)
            .readTimeout(30, TimeUnit.SECONDS)
            .build()

        fun enqueue(context: Context) {
            val constraints = Constraints.Builder()
                .setRequiredNetworkType(NetworkType.CONNECTED)
                .build()

            val request = OneTimeWorkRequestBuilder<WashSyncWorker>()
                .setConstraints(constraints)
                .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 15, TimeUnit.SECONDS)
                .build()

            WorkManager.getInstance(context.applicationContext).enqueueUniqueWork(
                UNIQUE_WORK_NAME,
                ExistingWorkPolicy.APPEND_OR_REPLACE,
                request
            )
        }
    }
}