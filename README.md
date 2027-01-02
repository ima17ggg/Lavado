<div align="center">

![Control de Lavado & LavaFlota](./docs/banner.svg)

# Control de Lavado & LavaFlota

**Plataforma móvil y backend en tiempo real para el registro fotográfico (*Antes y Después*) y supervisión de lavado de unidades de transporte.**

<!-- Badges Backend & BD -->
![Rust](https://img.shields.io/badge/Rust-Edition_2021-000000?style=for-the-badge&logo=rust&logoColor=white)
![Axum](https://img.shields.io/badge/Axum_0.8-REST_%2B_WebSockets-0A5C52?style=for-the-badge&logo=rust&logoColor=white)
![SQL Server](https://img.shields.io/badge/Microsoft_SQL_Server-T--SQL-CC2927?style=for-the-badge&logo=microsoftsqlserver&logoColor=white)
![JWT](https://img.shields.io/badge/JWT_%2B_Argon2id-Seguridad-0A4A7A?style=for-the-badge&logo=jsonwebtokens&logoColor=white)

<!-- Badges Móviles & CI -->
![Android](https://img.shields.io/badge/Android_Nativo-LavaFlota-3DDC84?style=for-the-badge&logo=android&logoColor=white)
![Kotlin](https://img.shields.io/badge/Kotlin_2.0-Jetpack_Compose-7F52FF?style=for-the-badge&logo=kotlin&logoColor=white)
![iOS](https://img.shields.io/badge/iOS_17%2B-Control_de_Lavado-000000?style=for-the-badge&logo=apple&logoColor=white)
![SwiftUI](https://img.shields.io/badge/Swift_5.9-SwiftUI-F05138?style=for-the-badge&logo=swift&logoColor=white)
![GitHub Actions](https://img.shields.io/badge/GitHub_Actions-IPA_CI%2FCD-2088FF?style=for-the-badge&logo=githubactions&logoColor=white)

</div>

---

## Descripción General

El proyecto resuelve la operación diaria de un patio de lavado de camiones mediante **dos aplicaciones móviles nativas** conectadas a un **servidor propio de alto rendimiento en Rust y SQL Server**:

1. **LavaFlota (App Android para Trabajadores — Sin Login y *Offline-First*)**:
   - Permite registrar camiones en **2 etapas**: fotografía de entrada (**Antes**), número económico de la unidad y si incluye **lavado interior**; al terminar el servicio, captura la fotografía final (**Después**) con pantalla de comparación y confirmación.
   - Si en el patio de lavado se pierde el Wi-Fi o los datos móviles, almacena los registros en **SQLite (Room)** y las fotografías optimizadas en almacenamiento interno persistente, sincronizándolos automáticamente en segundo plano con **WorkManager** apenas vuelve la red.
2. **Control de Lavado (App iOS para el Encargado — Con Login y Tiempo Real)**:
   - Protegida mediante inicio de sesión con **JWT almacenado en iOS Keychain**.
   - Conectada por **WebSocket (`/ws`)** al servidor Rust para recibir al instante cada camión registrado, su estado (*Pendiente* / *Terminado*), si llevó lavado interior o solo exterior, indicadores del día y comparativa fotográfica **Antes vs. Después** con visor a pantalla completa.

---

## Arquitectura y Flujo de Datos

```mermaid
flowchart LR
    subgraph Android["🤖 Android · LavaFlota (Trabajador)"]
        CAM["CameraX + Exif\nCompresión JPEG"] --> ROOM[("Room SQLite\n+ filesDir/evidencias")]
        ROOM --> WM["WorkManager\nCola Offline-First"]
    end

    subgraph Backend["🦀 Servidor Rust (Axum 0.8)"]
        REST["API REST\n/api/worker & /api/washes"]
        DISK[("Carpeta ./uploads\nValidación Magic Bytes")]
        WS["Hub WebSocket\ntokio::sync::broadcast"]
    end

    subgraph DB["🗄️ Microsoft SQL Server"]
        SQL[("LavadoCamionesDB\nmanagers · truck_washes · wash_photos")]
    end

    subgraph iOS["🍎 iOS · Control de Lavado (Encargado)"]
        LOGIN["Login JWT\niOS Keychain"] --> LIVE["Dashboard SwiftUI\nURLSessionWebSocketTask"]
    end

    WM -- "PUT /api/worker/washes/{id}\nPOST .../photos (Multipart)" --> REST
    REST --> DISK
    REST <-->|"Tiberius TDS Pool\nTransacciones UPDLOCK"| SQL
    REST -- "Emite evento JSON" --> WS
    WS == "Push en Tiempo Real (/ws)" ==> LIVE
    LIVE -- "GET /api/washes?date=&tz=" --> REST
```

---

## Tecnologías Utilizadas

| Capa | Tecnología / Librería | Propósito en el proyecto |
| :--- | :--- | :--- |
| **Backend (`server-rust`)** | **Rust (Edition 2021)** + **Tokio `1.55`** | Runtime asíncrono multi-hilo de bajo consumo de memoria. |
| | **Axum `0.8`** + **Tower-HTTP `0.7`** | Servidor HTTP REST, subida `Multipart`, archivos estáticos y servidor WebSocket (`/ws`). |
| | **Tiberius `0.13`** | Cliente nativo TDS para Microsoft SQL Server con pool interno reutilizable (`Semaphore` + chequeo de salud). |
| | **Argon2 `0.6`** + **JSONWebToken `12`** | Cifrado de contraseñas con Argon2id (formato PHC) y firma/validación de tokens JWT (`HS256` vía `rust_crypto`). |
| | **Chrono `0.4`** + **Tracing** | Cálculo de rangos horarios locales sin desfase UTC nocturno y bitácoras HTTP sin filtración de credenciales. |
| **Base de Datos (`database`)** | **Microsoft SQL Server (T-SQL)** | Almacenamiento relacional con `DATETIMEOFFSET(3)`, claves UUID idempotentes e índices cubrientes por fecha. |
| **Android (`android`)** | **Kotlin `2.0.21`** + **Jetpack Compose (Material 3)** | Interfaz declarativa moderna de **LavaFlota** en 5 pantallas reactivas. |
| | **CameraX `1.4`** + **ExifInterface `1.3`** | Visor de cámara integrado con guías de encuadre, flash, corrección de rotación EXIF y compresión JPEG (`≤ 1600 px`). |
| | **Room `2.6` (KSP)** | Base de datos SQLite local con relaciones `1:N` (`WashWithPhotos`) y consultas reactivas con `Flow`. |
| | **WorkManager `2.9`** + **OkHttp `4.12`** + **Coil `2.7`** | Sincronización automática diferida cuando regresa el internet y renderizado eficiente de miniaturas. |
| **iOS (`ios`)** | **Swift `5.9`** + **SwiftUI (iOS 17+)** | Interfaz nativa para iPhone con ilustración vectorial en `Canvas`, filtro de calendario y visor fotográfico. |
| | **URLSessionWebSocketTask** + **Keychain (`Security`)** | Conexión en tiempo real con reconexión exponencial (`3s → 30s`) y resguardo seguro del JWT en el llavero de iOS. |
| **CI/CD (`.github`)** | **GitHub Actions (`macos-15`)** + **XcodeGen** | Generación automática del `.xcodeproj` en la nube y compilación del instalador `ControlLavado.ipa` (`arm64`). |

---

## Estructura Completa del Proyecto Explicada

```text
Lavado/
├── .gitignore                              # Protección global de secretos (.env), binarios, target/ y uploads/
├── README.md                               # Documentación general y arquitectura del sistema
├── docs/
│   └── banner.svg                          # Banner vectorial principal del repositorio
│
├── .github/
│   └── workflows/
│       └── ios-ipa.yml                     # Pipeline CI/CD en macOS-15 para compilar y publicar el .ipa de iPhone
│
├── database/
│   └── schema.sql                          # Script T-SQL de creación de BD, tablas, restricciones e índices
│
├── server-rust/                            # BACKEND EN RUST + SQL SERVER + WEBSOCKETS
│   ├── Cargo.toml                          # Manifiesto de dependencias de Rust
│   ├── .env                                # Variables de entorno locales (ignoradas en Git)
│   ├── uploads/                            # Almacenamiento físico en disco: uploads/<wash_id>/<STAGE>_<photo_id>.jpg
│   └── src/
│       ├── main.rs                         # Inicialización de logs, creación de ./uploads, seed inicial y arranque TCP
│       ├── config.rs                       # Carga validada de variables de entorno con Debug censurado ([REDACTED])
│       ├── state.rs                        # Estado global compartido (AppConfig + SqlRepository + canal broadcast WS)
│       ├── error.rs                        # Enum centralizado AppError con respuestas JSON HTTP estandarizadas
│       ├── models.rs                       # DTOs de entrada/salida (WashDto, WashPhotoDto, WsEvent, filtros de fecha)
│       ├── auth.rs                         # Hashing Argon2id, generación/verificación JWT y extractor AuthManager
│       ├── db.rs                           # Pool de conexiones SQL Server y consultas transaccionales (UPDLOCK/REPEATABLE READ)
│       ├── ws.rs                           # Handshake autenticado de WebSocket, envío en vivo, resync y keepalive Ping (25s)
│       └── routes/
│           ├── mod.rs                      # Ensamblado del Router Axum, límites de tamaño (12 MB) y trazas seguras
│           ├── worker.rs                   # Rutas de trabajadores: validación UUID, magic bytes de imagen y upsert idempotente
│           └── manager.rs                  # Rutas protegidas del encargado: login, perfil (/me) y listado filtrado por día/zona
│
├── android/                                # APP NATIVA ANDROID — "LAVAFLOTA" (TRABAJADORES)
│   ├── settings.gradle.kts                 # Configuración de repositorios Google/Maven e inclusión de :app
│   ├── build.gradle.kts                    # Versiones globales de Android Gradle Plugin, Kotlin 2.0, Compose y KSP
│   ├── gradle.properties                   # Parámetros de memoria de la JVM (-Xmx2048m) y activación de AndroidX
│   └── app/
│       ├── build.gradle.kts                # SDK (26..35), opciones Java 17 y dependencias de la app
│       └── src/main/
│           ├── AndroidManifest.xml         # Permisos (CAMERA, INTERNET), tráfico HTTP LAN y registro de FileProvider
│           ├── res/
│           │   ├── values/strings.xml      # Nombre de la aplicación
│           │   └── xml/file_paths.xml      # Permiso de escritura segura en almacenamiento interno (filesDir/evidencias/)
│           └── java/com/lavado/trabajador/
│               ├── MainActivity.kt         # Pantalla principal de LavaFlota, KPIs, botón '+' y enrutador de las 5 vistas
│               ├── data/
│               │   ├── LocalEntities.kt    # Tablas Room: LocalWashEntity, LocalPhotoEntity y relación WashWithPhotos
│               │   ├── WashDao.kt          # Consultas SQLite reactivas (Flow) de pendientes, completados y cola sin red
│               │   ├── WashDatabase.kt     # Instancia Singleton thread-safe de Room ("lavado_offline.db")
│               │   └── ServerPrefs.kt      # Persistencia local de la URL del servidor Rust y X-Worker-Api-Key opcional
│               ├── util/
│               │   └── PhotoStorage.kt     # Creación de archivos de cámara, lectura de orientación EXIF y compresión JPEG
│               ├── sync/
│               │   └── WashSyncWorker.kt   # CoroutineWorker con restricción NetworkType.CONNECTED y reintento exponencial
│               └── ui/
│                   ├── Theme.kt            # Paleta visual LavaFlota (terracota, crema, durazno) y formato 24h (HH:mm)
│                   ├── WorkerViewModel.kt  # Máquina de estados de navegación y operaciones asíncronas sobre Room/WorkManager
│                   ├── components/
│                   │   ├── TopHeaderBar.kt # Barra superior con contador de pendientes offline y modal de configuración de IP
│                   │   └── WhashItemCard.kt# Tarjetas KPI, selector segmentado y tarjeta individual de unidad
│                   └── tabs/
│                       ├── CaptureTab.kt   # Visor oscuro integrado de CameraX + formulario "Registrar camión" (Antes)
│                       ├── PendingTab.kt   # Ficha de unidad ("Detalles del lavado") con botón "Terminar camión"
│                       └── CompletedTab.kt # Pantalla "Revisión final" comparativa con confirmación "¿Está terminado? No / Sí"
│
└── ios/                                    # APP NATIVA iOS — "CONTROL DE LAVADO" (ENCARGADO)
    ├── project.yml                         # Especificación XcodeGen para construir el .xcodeproj sin requerir Mac local
    └── ControlLavado/
        ├── Info.plist                      # Configuración base de red local (ATS)
        ├── ControlLavadoApp.swift          # Punto de entrada SwiftUI y gestión de ciclo de vida (foreground/background)
        ├── Theme.swift                     # Paleta corporativa (#0A5C52, #0366B4), StatusBadge y formateadores de fecha/hora
        ├── Models.swift                    # Estructuras Codable sincronizadas con los DTOs de Rust
        ├── KeychainStore.swift             # Almacenamiento cifrado del token JWT en el Keychain nativo de iOS
        ├── ManagerViewModel.swift          # Lógica de sesión, consulta filtrada por fecha/zona y cliente WebSocket resiliente
        ├── LoginView.swift                 # Inicio de sesión con ilustración vectorial nativa (Canvas) y hoja redondeada
        ├── DashboardView.swift             # Panel de supervisión con calendario, KPIs (Total/Terminados/Pendientes) y lista viva
        └── WashDetailView.swift            # Detalle de unidad con comparativa Antes vs. Después y zoom a pantalla completa
```

---

## Detalle de Módulos Clave

### 1. Base de Datos (`database/schema.sql`)
- **`dbo.managers`**: almacena las cuentas de supervisión con contraseñas cifradas en Argon2id.
- **`dbo.truck_washes`**: usa como llave primaria el **UUID generado en el celular Android**, haciendo que cualquier reintento de sincronización tras recuperar internet sea **idempotente** (nunca duplica camiones). Incluye el índice cubriente `IX_truck_washes_created_at` para búsquedas instantáneas por día.
- **`dbo.wash_photos`**: vincula múltiples fotos de etapa `BEFORE` (*Antes*) y `AFTER` (*Después*) con borrado en cascada (`ON DELETE CASCADE`).

### 2. Servidor Backend (`server-rust/`)
- **Seguridad desde la configuración (`config.rs`)**: exige secretos reales desde `.env` (valida `JWT_SECRET ≥ 32` caracteres), implementa `fmt::Debug` manual censurando contraseñas con `[REDACTED]` y oculta *query strings* en los logs HTTP (`routes/mod.rs`).
- **Validación estricta de archivos (`routes/worker.rs`)**: comprueba que el `wash_id` sea un UUID válido y exista en SQL Server **antes** de escribir en disco, lee el stream por *chunks* con tope de `10 MB` e inspecciona los **magic bytes** binarios reales (`JPEG`, `PNG` o `WebP`).
- **Concurrencia sin condiciones de carrera (`db.rs` y `ws.rs`)**: transacciones con `WITH (UPDLOCK, HOLDLOCK)` que impiden que un reintento viejo regrese un camión `COMPLETED` a `IN_PROGRESS`, y canal WebSocket que notifica `resync_required` si un cliente móvil tuvo microcortes de señal.

### 3. App Android Trabajadores (`android/`)
- **Almacenamiento seguro**: usa `context.filesDir/evidencias/` (a través de `FileProvider`) en lugar de la caché temporal, evitando que Android elimine evidencias aún no sincronizadas cuando queda poco espacio.
- **Optimización fotográfica (`PhotoStorage.kt`)**: decodifica dimensiones sin saturar la RAM, corrige el giro EXIF de sensores móviles y comprime a JPEG (`1600 px`, calidad `82%`), reduciendo fotos de ~15 MB a ~400 KB.

### 4. App iOS Encargado (`ios/`)
- **Tiempo real inteligente (`ManagerViewModel.swift`)**: envía el JWT en el encabezado `Authorization: Bearer` durante el handshake del WebSocket, aplica backoff exponencial si el servidor se reinicia, cierra limpiamente el socket al pasar a segundo plano y recupera automáticamente eventos al volver a primer plano.

---

## Endpoints de la API y WebSocket

| Método | Ruta | Autenticación | Descripción |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/health` | Pública | Verificación de estado del servidor (`{"status":"ok"}`). |
| `PUT` | `/api/worker/washes/{id}` | `X-Worker-Api-Key` *(por dispositivo QR)* | Crea o actualiza camión (`±24h`, bloquea edición `409` si ya es `COMPLETED`) y audita `device_id`. |
| `POST` | `/api/worker/washes/{id}/photos` | `X-Worker-Api-Key` *(por dispositivo QR)* | Sube foto (máx. `4` por camión, `create_new`, recomprime JPEG limpio sin EXIF/GPS) y audita. |
| `POST` | `/api/auth/login` | Pública *(rate limit IP+usuario y lockout)* | Autentica con Argon2id (`spawn_blocking` ≤ 4 hilos) y emite JWT `HS256` con `token_version`. |
| `GET` | `/api/auth/me` | `Bearer <JWT>` | Devuelve perfil activo y bandera `must_change_password`. |
| `POST` | `/api/auth/change-password` | `Bearer <JWT>` | Exige clave fuerte (`≥ 12` caracteres), limpia primer inicio e incrementa `token_version`. |
| `POST` | `/api/auth/logout-all` | `Bearer <JWT>` | Incrementa `token_version` para revocar todos los tokens y WebSockets activos. |
| `GET` / `POST` | `/api/admin/devices` | `Bearer <JWT>` | Lista celulares del patio o genera una llave única de 256 bits con payload QR de alta. |
| `POST` | `/api/admin/devices/{id}/revoke` | `Bearer <JWT>` | Revoca de inmediato el acceso de un celular extraviado o dado de baja. |
| `GET` | `/api/admin/audit` | `Bearer <JWT>` | Consulta los últimos eventos de la bitácora inmutable `dbo.audit_log`. |
| `GET` | `/api/washes?date=YYYY-MM-DD&tz=-06:00` | `Bearer <JWT>` | Lista las unidades del día respetando los límites exactos de la zona horaria local. |
| `GET` | `/uploads/{wash_id}/{filename}` | `Bearer <JWT>` | Sirve fotografías de evidencia validando UUID, anti-path-traversal y `nosniff`. |
| `GET` | `/ws` | `Bearer <JWT>` *(máx. 3 por cuenta)* | Canal WebSocket seguro (`wss://`) que se cierra automáticamente al expirar o revocar el JWT. |

---

## Guía Rápida de Ejecución

### 1. Base de Datos (SQL Server)
Con SQL Server escuchando por TCP/IP en el puerto `1433`:
```powershell
sqlcmd -S 127.0.0.1,1433 -U sa -P "TU_PASSWORD" -C -i "database\schema.sql"
```

### 2. Servidor Rust
Configura tu archivo `server-rust/.env` y ejecuta:
```powershell
cd server-rust
cargo test
cargo run --release
```

### 3. App Android (LavaFlota)
1. Abre la carpeta `android/` en **Android Studio**.
2. Ejecuta en un dispositivo físico por Wi-Fi/USB (usando `https://TU_IP_LOCAL:8443`) y vincula el equipo escaneando el QR desde la app iPhone.

> **Nota sobre certificados HTTPS locales:** el APK incluye la CA raíz local de Caddy en `android/app/src/main/res/raw/lavado_ca.crt` (e ignora CAs instaladas por el usuario). Si alguna vez borras la carpeta de datos de Caddy (`%APPDATA%\Caddy`), se generará una nueva CA y deberás copiarla de nuevo a `res/raw/lavado_ca.crt` y recompilar el APK. Si usas un dominio público (Cloudflare, `ts.net` o Let's Encrypt), no hace falta actualizar este archivo.

### 4. App iOS (Control de Lavado)
- **Con Mac**: ejecuta `xcodegen generate` dentro de `ios/` y abre `ControlLavado.xcodeproj` en Xcode.
- **Desde Windows (sin Mac)**: haz `git push` a GitHub; el workflow `.github/workflows/ios-ipa.yml` compilará automáticamente en `macos-15` y publicará el instalador **`ControlLavado-IPA`** en la pestaña **Actions**, listo para instalar en tu iPhone con **Sideloadly** o **AltStore**.
