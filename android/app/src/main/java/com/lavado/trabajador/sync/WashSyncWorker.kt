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

        // C1 + C3: Rechazar sincronización si no es HTTPS o el equipo aún no se ha vinculado por QR
        if (!baseUrl.startsWith("https://", ignoreCase = true) || apiKey.isEmpty()) {
            return@withContext Result.retry()
        }

        val dao = WashDatabase.get(applicationContext).washDao()

        try {
            val unsyncedPhotos = dao.getUnsyncedPhotos()
            val washesWithPendingPhotos = unsyncedPhotos.map { it.washId }.toSet()

            // 1. Crear primero como IN_PROGRESS los camiones que aún tienen fotos pendientes,
            //    porque una vez sellados como COMPLETED el servidor bloquea cambios con HTTP 409 (C3).
            for (wash in dao.getUnsyncedWashes()) {
                if (wash.id in washesWithPendingPhotos && wash.status == "COMPLETED") {
                    syncWashMetadata(baseUrl, apiKey, wash.copy(status = "IN_PROGRESS", completedAtIso = null))
                } else {
                    syncWashMetadata(baseUrl, apiKey, wash)
                    dao.markWashSynced(wash.id)
                }
            }

            // 2. Subir todas las fotografías pendientes (máx 4 por camión, create_new en servidor)
            for (photo in unsyncedPhotos) {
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

                val req = Request.Builder()
                    .url("$baseUrl/api/worker/washes/${photo.washId}/photos")
                    .header("X-Worker-Api-Key", apiKey)
                    .post(multipartBody)
                    .build()

                httpClient.newCall(req).execute().use { resp ->
                    when {
                        resp.isSuccessful || resp.code == 409 -> {
                            // 200 OK o 409 Conflict (foto ya recibida previamente o tope de 4 fotos alcanzado)
                            dao.markPhotoUploaded(photo.id)
                        }
                        resp.code == 401 -> {
                            Log.w(TAG, "Dispositivo no autorizado o revocado (401)")
                            return@withContext Result.failure()
                        }
                        else -> {
                            Log.w(TAG, "Fallo temporal al subir foto ${photo.id}: HTTP ${resp.code}")
                            return@withContext Result.retry()
                        }
                    }
                }
            }

            // 3. Sellar finalmente como COMPLETED los camiones cuyas fotos acaban de terminar de subirse
            for (wash in dao.getUnsyncedWashes()) {
                syncWashMetadata(baseUrl, apiKey, wash)
                dao.markWashSynced(wash.id)
            }

            Result.success()
        } catch (e: SecurityException) {
            Log.w(TAG, "Dispositivo revocado: ${e.message}")
            Result.failure()
        } catch (e: Exception) {
            Log.w(TAG, "Sin conexión HTTPS o servidor no disponible, se reintentará: ${e.message}")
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

        val req = Request.Builder()
            .url("$baseUrl/api/worker/washes/${wash.id}")
            .header("X-Worker-Api-Key", apiKey)
            .put(payload.toString().toRequestBody("application/json".toMediaType()))
            .build()

        httpClient.newCall(req).execute().use { resp ->
            when {
                resp.isSuccessful -> return
                resp.code == 409 -> return // Ya estaba sellado como COMPLETED en SQL Server
                resp.code == 401 -> throw SecurityException("Dispositivo revocado (401)")
                else -> throw RuntimeException("HTTP ${resp.code} al sincronizar camión ${wash.truckNumber}")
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
