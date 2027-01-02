package com.lavado.trabajador.data

import androidx.room.Embedded
import androidx.room.Entity
import androidx.room.ForeignKey
import androidx.room.Index
import androidx.room.PrimaryKey
import androidx.room.Relation

@Entity(tableName = "local_washes")
data class LocalWashEntity(
    @PrimaryKey val id: String,
    val truckNumber: String,
    val interiorWash: Boolean,
    val status: String,
    val localDate: String,
    val createdAtIso: String,
    val completedAtIso: String?,
    val metadataSynced: Boolean = false
)

@Entity(
    tableName = "local_photos",
    foreignKeys = [
        ForeignKey(
            entity = LocalWashEntity::class,
            parentColumns = ["id"],
            childColumns = ["washId"],
            onDelete = ForeignKey.CASCADE
        )
    ],
    indices = [Index("washId")]
)

data class LocalPhotoEntity(
    @PrimaryKey val id: String,
    val washId: String,
    val stage: String, // "BEFORE" | "AFTER"
    val localPath: String,
    val uploaded: Boolean = false,
    val createdAtMillis: Long = System.currentTimeMillis()
)

data class WashWithPhotos(
    @Embedded val wash: LocalWashEntity,
    @Relation(parentColumn = "id", entityColumn = "washId")
    val photos: List<LocalPhotoEntity>
) {
    val beforePhotos: List<LocalPhotoEntity>
        get() = photos.filter { it.stage == "BEFORE" }.sortedBy { it.createdAtMillis }

    val afterPhotos: List<LocalPhotoEntity>
        get() = photos.filter { it.stage == "AFTER" }.sortedBy { it.createdAtMillis }

    val isFullySynced: Boolean
        get() = wash.metadataSynced && photos.all { it.uploaded }
}