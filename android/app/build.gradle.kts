import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
    id("com.google.devtools.ksp")
}

val localProps = Properties().apply {
    val file = rootProject.file("local.properties")
    if (file.exists()) {
        file.inputStream().use { load(it) }
    }
}

fun escapeBuildConfigString(raw: String): String =
    "\"" + raw.trim().replace("\\", "\\\\").replace("\"", "\\\"") + "\""

android {
    namespace = "com.lavado.trabajador"
    compileSdk {
        version = release(37) {
            minorApiLevel = 2
        }
    }

    defaultConfig {
        applicationId = "com.lavado.trabajador"
        minSdk = 26
        targetSdk = 37
        versionCode = 2
        versionName = "1.1.0"

        // C3: Ninguna API key se compila dentro del APK; cada celular se da de alta escaneando un QR único.
        val defaultServerUrl = localProps.getProperty("SERVER_URL")
            ?: System.getenv("SERVER_URL")
            ?: "https://192.168.1.100:8443"

        buildConfigField("String", "DEFAULT_SERVER_URL", escapeBuildConfigString(defaultServerUrl))
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }
}

dependencies {
    // Interfaz Jetpack Compose + Material 3 + Íconos
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended:1.7.8")

    // Ciclo de vida y ViewModel para Compose
    implementation("androidx.core:core-ktx:1.20.0")
    implementation("androidx.activity:activity-compose:1.13.1")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.11.1")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.1")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.11.1")

    // Room: Base de datos SQLite local (modo sin internet)
    val roomVersion = "2.8.5"
    implementation("androidx.room:room-runtime:$roomVersion")
    implementation("androidx.room:room-ktx:$roomVersion")
    ksp("androidx.room:room-compiler:$roomVersion")

    // WorkManager: Sincronización automática en segundo plano al detectar red
    implementation("androidx.work:work-runtime-ktx:2.12.0")

    // C3: Decodificación QR offline (ZXing); el cifrado AES-256-GCM usa AndroidKeyStore nativo del sistema
    implementation("com.google.zxing:core:3.6.0")

    // Corrección de rotación de fotos de cámara (EXIF), HTTPS (OkHttp 5) y carga de imágenes (Coil 3)
    implementation("androidx.exifinterface:exifinterface:1.4.2")
    implementation("com.squareup.okhttp3:okhttp:5.5.1")
    implementation("io.coil-kt.coil3:coil-compose:3.7.0")

    val cameraxVersion = "1.7.0"
    implementation("androidx.camera:camera-core:$cameraxVersion")
    implementation("androidx.camera:camera-camera2:$cameraxVersion")
    implementation("androidx.camera:camera-lifecycle:$cameraxVersion")
    implementation("androidx.camera:camera-view:$cameraxVersion")
}
