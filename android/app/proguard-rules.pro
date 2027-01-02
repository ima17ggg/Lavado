# Mantener entidades Room y Workers con reflexión de AndroidX
-keep class * extends androidx.room.RoomDatabase
-keep @androidx.room.Entity class *
-keep class * extends androidx.work.CoroutineWorker {
    public <init>(android.content.Context, androidx.work.WorkerParameters);
}

# Tink / AndroidX Security Crypto (EncryptedSharedPreferences)
-dontwarn com.google.crypto.tink.**
-keep class com.google.crypto.tink.** { *; }

# ZXing QR Core
-dontwarn com.google.zxing.**
