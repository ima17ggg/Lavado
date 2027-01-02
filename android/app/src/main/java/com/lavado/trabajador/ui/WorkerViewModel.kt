package com.lavado.trabajador.ui

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.lavado.trabajador.data.LocalPhotoEntity
import com.lavado.trabajador.data.LocalWashEntity
import com.lavado.trabajador.data.WashDatabase
import com.lavado.trabajador.data.WashWithPhotos
import com.lavado.trabajador.sync.WashSyncWorker
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import java.io.File
import java.time.Instant
import java.time.LocalDate
import java.util.UUID

sealed interface LavaScreen {
    data object Home : LavaScreen
    /** targetWashId == null -> Foto de entrada (Antes); con ID -> Foto final (Después) */
    data class Camera(val targetWashId: String?) : LavaScreen
    data class RegisterTruck(val photoId: String, val photoFile: File) : LavaScreen
    data class WashDetail(val washId: String) : LavaScreen
    data class FinalReview(
        val washId: String,
        val afterPhotoId: String,
        val afterPhotoFile: File
    ) : LavaScreen
}

class WorkerViewModel(application: Application) : AndroidViewModel(application) {

    companion object {
        const val MAX_PHOTOS_PER_WASH = 4
    }

    private val dao = WashDatabase.get(application).washDao()
    private val todayStr: String get() = LocalDate.now().toString()

    val pendingWashes: StateFlow<List<WashWithPhotos>> =
        dao.observeTodayPending(todayStr)
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyList())

    val completedWashes: StateFlow<List<WashWithPhotos>> =
        dao.observeTodayCompleted(todayStr)
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyList())

    val pendingUploadsCount: StateFlow<Int> =
        dao.observeTotalPendingUploads()
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), 0)

    private val _currentScreen = MutableStateFlow<LavaScreen>(LavaScreen.Home)
    val currentScreen: StateFlow<LavaScreen> = _currentScreen.asStateFlow()

    private val _selectedTab = MutableStateFlow(0)
    val selectedTab: StateFlow<Int> = _selectedTab.asStateFlow()

    fun selectTab(index: Int) {
        _selectedTab.value = index
    }

    fun goHome() {
        _currentScreen.value = LavaScreen.Home
    }

    fun startNewTruckCamera() {
        _currentScreen.value = LavaScreen.Camera(targetWashId = null)
    }

    fun openWashDetail(washId: String) {
        _currentScreen.value = LavaScreen.WashDetail(washId)
    }

    fun startFinishTruckCamera(washId: String) {
        viewModelScope.launch(Dispatchers.IO) {
            val existing = dao.getWashById(washId)
            val count = dao.countPhotosForWash(washId)
            if (existing != null && existing.status != "COMPLETED" && count < MAX_PHOTOS_PER_WASH) {
                _currentScreen.value = LavaScreen.Camera(targetWashId = washId)
            }
        }
    }

    fun onPhotoCaptured(photoId: String, file: File, targetWashId: String?) {
        if (targetWashId == null) {
            _currentScreen.value = LavaScreen.RegisterTruck(photoId, file)
        } else {
            _currentScreen.value = LavaScreen.FinalReview(targetWashId, photoId, file)
        }
    }

    fun retakeBeforePhoto(discardedFile: File) {
        viewModelScope.launch(Dispatchers.IO) { discardedFile.delete() }
        _currentScreen.value = LavaScreen.Camera(targetWashId = null)
    }

    fun rejectFinalReviewAndRetake(washId: String, discardedAfterFile: File) {
        viewModelScope.launch(Dispatchers.IO) { discardedAfterFile.delete() }
        _currentScreen.value = LavaScreen.Camera(targetWashId = washId)
    }

    fun saveNewPendingTruck(
        truckNumber: String,
        interiorWash: Boolean,
        photoId: String,
        photoFile: File
    ) {
        val cleanNumber = truckNumber.trim().uppercase()
        if (cleanNumber.isEmpty()) return

        viewModelScope.launch(Dispatchers.IO) {
            val washId = UUID.randomUUID().toString()
            val wash = LocalWashEntity(
                id = washId,
                truckNumber = cleanNumber,
                interiorWash = interiorWash,
                status = "IN_PROGRESS",
                localDate = LocalDate.now().toString(),
                createdAtIso = Instant.now().toString(),
                completedAtIso = null,
                metadataSynced = false
            )
            val beforePhoto = LocalPhotoEntity(
                id = photoId,
                washId = washId,
                stage = "BEFORE",
                localPath = photoFile.absolutePath,
                uploaded = false
            )
            dao.upsertWash(wash)
            dao.insertPhotos(listOf(beforePhoto))
            WashSyncWorker.enqueue(getApplication())

            _selectedTab.value = 0
            _currentScreen.value = LavaScreen.Home
        }
    }

    fun confirmCompleteTruck(
        washId: String,
        afterPhotoId: String,
        afterPhotoFile: File
    ) {
        viewModelScope.launch(Dispatchers.IO) {
            val existing = dao.getWashById(washId) ?: return@launch
            if (existing.status == "COMPLETED") return@launch

            val photoCount = dao.countPhotosForWash(washId)
            if (photoCount >= MAX_PHOTOS_PER_WASH) {
                afterPhotoFile.delete()
                return@launch
            }

            val updated = existing.copy(
                status = "COMPLETED",
                completedAtIso = Instant.now().toString(),
                metadataSynced = false
            )
            val afterPhoto = LocalPhotoEntity(
                id = afterPhotoId,
                washId = washId,
                stage = "AFTER",
                localPath = afterPhotoFile.absolutePath,
                uploaded = false
            )
            dao.upsertWash(updated)
            dao.insertPhotos(listOf(afterPhoto))
            WashSyncWorker.enqueue(getApplication())

            _selectedTab.value = 1
            _currentScreen.value = LavaScreen.Home
        }
    }

    fun triggerManualSync() {
        WashSyncWorker.enqueue(getApplication())
    }
}
