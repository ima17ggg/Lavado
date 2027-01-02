package com.lavado.trabajador.data

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query
import androidx.room.Transaction
import kotlinx.coroutines.flow.Flow

@Dao
interface WashDao {
    @Transaction
    @Query(
        """
        SELECT * FROM local_washes
        WHERE localDate = :today AND status = 'IN_PROGRESS'
        ORDER BY createdAtIso DESC
        """
    )
    fun observeTodayPending(today: String): Flow<List<WashWithPhotos>>

    @Transaction
    @Query(
        """
        SELECT * FROM local_washes
        WHERE localDate = :today AND status = 'COMPLETED'
        ORDER BY completedAtIso DESC, createdAtIso DESC
        """
    )
    fun observeTodayCompleted(today: String): Flow<List<WashWithPhotos>>

    @Query(
        """
        SELECT (SELECT COUNT(*) FROM local_washes WHERE metadataSynced = 0)
        + (SELECT COUNT(*) FROM local_photos WHERE uploaded = 0)
        """
    )
    fun observeTotalPendingUploads(): Flow<Int>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertWash(wash: LocalWashEntity)

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun insertPhotos(photos: List<LocalPhotoEntity>)

    @Query("SELECT COUNT(*) FROM local_photos WHERE washId = :washId")
    suspend fun countPhotosForWash(washId: String): Int

    @Query("SELECT * FROM local_washes WHERE id = :id LIMIT 1")
    suspend fun getWashById(id: String): LocalWashEntity?

    @Query("SELECT * FROM local_washes WHERE metadataSynced = 0 ORDER BY createdAtIso ASC")
    suspend fun getUnsyncedWashes(): List<LocalWashEntity>

    @Query("SELECT * FROM local_photos WHERE uploaded = 0 ORDER BY createdAtMillis ASC")
    suspend fun getUnsyncedPhotos(): List<LocalPhotoEntity>

    @Query("UPDATE local_washes SET metadataSynced = 1 WHERE id = :id")
    suspend fun markWashSynced(id: String)

    @Query("UPDATE local_photos SET uploaded = 1 WHERE id = :photoId")
    suspend fun markPhotoUploaded(photoId: String)
}
