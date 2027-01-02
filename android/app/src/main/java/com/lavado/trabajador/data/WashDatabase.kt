package com.lavado.trabajador.data

import android.content.Context
import androidx.room.Database
import androidx.room.Room
import androidx.room.RoomDatabase

@Database(
    entities = [LocalWashEntity::class, LocalPhotoEntity::class],
    version = 1,
    exportSchema = false
)
abstract class WashDatabase : RoomDatabase() {
    abstract fun washDao(): WashDao

    companion object {
        @Volatile
        private var INSTANCE: WashDatabase? = null

        fun get(context: Context): WashDatabase {
            return INSTANCE ?: synchronized(this) {
                INSTANCE ?: Room.databaseBuilder(
                    context.applicationContext,
                    WashDatabase::class.java,
                    "lavado-offline-db"
                )
                    .fallbackToDestructiveMigration(dropAllTables = true)
                    .build()
                    .also { INSTANCE = it }
            }
        }
    }
}