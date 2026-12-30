package com.lavado.trabajador.util

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import android.net.Uri
import androidx.core.content.FileProvider
import androidx.exifinterface.media.ExifInterface
import java.io.File
import java.io.FileOutputStream
import java.util.UUID
import kotlin.math.max
import kotlin.math.roundToInt

data class CapturedPhoto(
    val id: String,
    val file: File,
    val contentUri: Uri
)

object PhotoStorage {
    private const val MAX_DIMENSION = 1600
    private const val JPEG_QUALITY = 82

    /** Prepara un archivo vacío y su Uri segura antes de abrir la app de Cámara. */
    fun prepareCameraPhoto(context: Context): CapturedPhoto {
        val photoId = UUID.randomUUID().toString()
        val folder = File(context.filesDir, "evidencias").apply { mkdirs() }
        val file = File(folder, "IMG_${photoId}.jpg")
        val uri = FileProvider.getUriForFile(
            context,
            "${context.packageName}.fileprovider",
            file
        )
        return CapturedPhoto(id = photoId, file = file, contentUri = uri)
    }

    /** Endereza la rotación EXIF y comprime la foto recién tomada por la cámara. */
    fun optimizeCapturedFile(file: File): Boolean {
        if (!file.exists() || file.length() == 0L) return false

        val rotation = readExifRotation(file.absolutePath)

        // 1. Leer solo dimensiones sin cargar toda la foto de 48 MP en RAM
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(file.absolutePath, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return false

        // 2. Calcular factor de reducción rápido (potencia de 2)
        var sampleSize = 1
        while (max(bounds.outWidth, bounds.outHeight) / (sampleSize * 2) >= MAX_DIMENSION) {
            sampleSize *= 2
        }

        val decodeOpts = BitmapFactory.Options().apply { inSampleSize = sampleSize }
        val rawBitmap = BitmapFactory.decodeFile(file.absolutePath, decodeOpts) ?: return false

        // 3. Escalar exacto a máximo 1600 px y aplicar rotación si estaba girada
        val longestSide = max(rawBitmap.width, rawBitmap.height)
        val scale = if (longestSide > MAX_DIMENSION) {
            MAX_DIMENSION.toFloat() / longestSide.toFloat()
        } else {
            1f
        }

        val matrix = Matrix().apply {
            if (scale < 1f) postScale(scale, scale)
            if (rotation != 0f) postRotate(rotation)
        }

        val finalBitmap = if (scale < 1f || rotation != 0f) {
            Bitmap.createBitmap(
                rawBitmap,
                0,
                0,
                rawBitmap.width,
                rawBitmap.height,
                matrix,
                true
            ).also {
                if (it !== rawBitmap) rawBitmap.recycle()
            }
        } else {
            rawBitmap
        }

        // 4. Sobrescribir el archivo con el JPEG ligero y ya enderezado
        FileOutputStream(file, false).use { out ->
            finalBitmap.compress(Bitmap.CompressFormat.JPEG, JPEG_QUALITY, out)
            out.flush()
        }
        finalBitmap.recycle()
        return true
    }

    private fun readExifRotation(path: String): Float {
        return try {
            val exif = ExifInterface(path)
            when (
                exif.getAttributeInt(
                    ExifInterface.TAG_ORIENTATION,
                    ExifInterface.ORIENTATION_NORMAL
                )
            ) {
                ExifInterface.ORIENTATION_ROTATE_90 -> 90f
                ExifInterface.ORIENTATION_ROTATE_180 -> 180f
                ExifInterface.ORIENTATION_ROTATE_270 -> 270f
                else -> 0f
            }
        } catch (_: Exception) {
            0f
        }
    }

    fun fileSizeKb(file: File): Int = (file.length() / 1024.0).roundToInt()
}