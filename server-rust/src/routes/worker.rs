use std::{io::Cursor, net::IpAddr, sync::Arc, time::Duration};

use axum::{
    extract::{Multipart, Path, State},
    Json,
};
use chrono::{DateTime, Utc};
use image::{codecs::jpeg::JpegEncoder, imageops::FilterType, ImageReader, Limits};
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use crate::{
    auth::{ClientIp, WorkerAuth},
    error::AppError,
    models::{AuditEntry, UpsertWashRequest, WashDto},
    state::AppState,
};

const MAX_PHOTO_BYTES: usize = 10 * 1024 * 1024; // 10 MB máx de entrada
const MAX_DECODED_IMAGE_DIM: u32 = 6000; // Protege contra bombas de descompresión PNG (M5)
const MAX_DECODED_ALLOC_BYTES: u64 = 64 * 1024 * 1024; // 64 MB RAM máx por decodificación
const MAX_OUTPUT_JPEG_DIM: u32 = 2048;
const OUTPUT_JPEG_QUALITY: u8 = 85;
const MAX_TRUCK_NUMBER_LEN: usize = 32;
const MAX_CLOCK_SKEW_SECS: i64 = 24 * 3600; // ±24 horas respecto al reloj del servidor (C3)

fn enforce_worker_rate_limit(state: &AppState, ip: IpAddr) -> Result<(), AppError> {
    if !state.worker_limiter.check_and_record(ip) {
        return Err(AppError::TooManyRequests(
            "Demasiadas solicitudes desde este dispositivo. Intenta de nuevo en un minuto.".into(),
        ));
    }
    Ok(())
}

fn parse_uuid(value: &str, field_name: &str) -> Result<String, AppError> {
    Uuid::parse_str(value.trim())
        .map(|u| u.to_string())
        .map_err(|_| AppError::BadRequest(format!("{field_name} debe ser un UUID válido")))
}

fn validate_truck_number(raw: &str) -> Result<&str, AppError> {
    let clean = raw.trim();
    if clean.is_empty() || clean.len() > MAX_TRUCK_NUMBER_LEN {
        return Err(AppError::BadRequest(
            "El número del camión es obligatorio y debe tener entre 1 y 32 caracteres".into(),
        ));
    }
    if !clean
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
    {
        return Err(AppError::BadRequest(
            "El número del camión solo permite letras, números, espacios y guiones".into(),
        ));
    }
    Ok(clean)
}

/// C3: Solo acepta marcas de tiempo ISO-8601 dentro de ±24 horas de la hora real del servidor.
pub fn validate_timestamp_within_24h(raw: Option<&str>, field_name: &str) -> Result<(), AppError> {
    if let Some(val) = raw.map(str::trim).filter(|s| !s.is_empty()) {
        let parsed = DateTime::parse_from_rfc3339(val).map_err(|_| {
            AppError::BadRequest(format!(
                "El campo '{field_name}' debe tener formato ISO-8601 válido"
            ))
        })?;

        let skew_secs = (parsed.with_timezone(&Utc) - Utc::now())
            .num_seconds()
            .abs();
        if skew_secs > MAX_CLOCK_SKEW_SECS {
            return Err(AppError::BadRequest(format!(
                "El campo '{field_name}' excede la ventana permitida de ±24 horas respecto al servidor"
            )));
        }
    }
    Ok(())
}

fn has_valid_magic_bytes(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
        || (bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP")
}

/// M5: Decodifica la imagen con límites estrictos de memoria/píxeles (bloquea PNG bombs)
/// y la vuelve a codificar como JPEG puro sin metadatos EXIF ni coordenadas GPS.
pub fn sanitize_and_reencode_jpeg(raw_bytes: Vec<u8>) -> Result<Vec<u8>, AppError> {
    if !has_valid_magic_bytes(&raw_bytes) {
        return Err(AppError::BadRequest(
            "Formato de imagen no permitido (solo JPEG, PNG o WebP reales)".into(),
        ));
    }

    let mut reader = ImageReader::new(Cursor::new(&raw_bytes))
        .with_guessed_format()
        .map_err(|_| AppError::BadRequest("No se pudo reconocer el formato de imagen".into()))?;

    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DECODED_IMAGE_DIM);
    limits.max_image_height = Some(MAX_DECODED_IMAGE_DIM);
    limits.max_alloc = Some(MAX_DECODED_ALLOC_BYTES);
    reader.limits(limits);

    let decoded = reader.decode().map_err(|_| {
        AppError::BadRequest(
            "La imagen está dañada o supera las dimensiones máximas permitidas (6000x6000)".into(),
        )
    })?;

    let processed =
        if decoded.width() > MAX_OUTPUT_JPEG_DIM || decoded.height() > MAX_OUTPUT_JPEG_DIM {
            decoded.resize(
                MAX_OUTPUT_JPEG_DIM,
                MAX_OUTPUT_JPEG_DIM,
                FilterType::Triangle,
            )
        } else {
            decoded
        };

    let rgb = processed.to_rgb8();
    let mut clean_jpeg = Vec::with_capacity(256 * 1024);
    let mut encoder = JpegEncoder::new_with_quality(&mut clean_jpeg, OUTPUT_JPEG_QUALITY);
    encoder
        .encode_image(&rgb)
        .map_err(|e| AppError::Internal(format!("Fallo al recodificar JPEG limpio: {e}")))?;

    Ok(clean_jpeg)
}

pub async fn upsert_worker_wash(
    worker: WorkerAuth,
    ClientIp(ip): ClientIp,
    State(state): State<Arc<AppState>>,
    Path(wash_id): Path<String>,
    Json(req): Json<UpsertWashRequest>,
) -> Result<Json<WashDto>, AppError> {
    enforce_worker_rate_limit(&state, ip)?;

    let canonical_wash_id = parse_uuid(&wash_id, "wash_id")?;
    let clean_truck = validate_truck_number(&req.truck_number)?.to_string();

    if let Some(st) = req.status.as_deref() {
        if st != "IN_PROGRESS" && st != "COMPLETED" {
            return Err(AppError::BadRequest(
                "El estado debe ser IN_PROGRESS o COMPLETED".into(),
            ));
        }
    }

    validate_timestamp_within_24h(req.created_at.as_deref(), "created_at")?;
    validate_timestamp_within_24h(req.completed_at.as_deref(), "completed_at")?;

    let wash = state
        .db
        .upsert_wash(&canonical_wash_id, &req, worker.device_id.as_deref())
        .await?;

    let actor_id = worker
        .device_id
        .as_deref()
        .unwrap_or(&worker.device_name);
    let ip_str = ip.to_string();
    let details = format!("truck={} status={}", clean_truck, wash.status);
    state
        .audit(AuditEntry {
            actor_type: "WORKER_DEVICE",
            actor_id,
            action: "WASH_UPSERTED",
            target_id: Some(&canonical_wash_id),
            client_ip: &ip_str,
            details: Some(&details),
        })
        .await;

    state.broadcast_wash_event("wash_upserted", wash.clone());

    Ok(Json(wash))
}

pub async fn upload_worker_photo(
    worker: WorkerAuth,
    ClientIp(ip): ClientIp,
    State(state): State<Arc<AppState>>,
    Path(wash_id): Path<String>,
    mut multipart: Multipart,
) -> Result<Json<WashDto>, AppError> {
    enforce_worker_rate_limit(&state, ip)?;

    let canonical_wash_id = parse_uuid(&wash_id, "wash_id")?;

    let mut photo_id = Uuid::new_v4().to_string();
    let mut stage = String::from("BEFORE");
    let mut file_bytes: Option<Vec<u8>> = None;

    // B5: No filtrar errores internos de multer/multipart al cliente
    while let Some(mut field) = multipart.next_field().await.map_err(|e| {
        tracing::warn!("Multipart field error en upload_worker_photo: {e}");
        AppError::BadRequest("Solicitud multipart inválida o incompleta".into())
    })? {
        match field.name().unwrap_or("") {
            "photo_id" => {
                let val = field.text().await.unwrap_or_default();
                if !val.trim().is_empty() {
                    photo_id = parse_uuid(&val, "photo_id")?;
                }
            }
            "stage" => {
                let val = field.text().await.unwrap_or_default().trim().to_uppercase();
                if val != "BEFORE" && val != "AFTER" {
                    return Err(AppError::BadRequest(
                        "El campo 'stage' debe ser BEFORE o AFTER".into(),
                    ));
                }
                stage = val;
            }
            "file" => {
                let mut buffer = Vec::new();
                while let Some(chunk) = field.chunk().await.map_err(|e| {
                    tracing::warn!("Multipart chunk error en upload_worker_photo: {e}");
                    AppError::BadRequest("No se pudo recibir el archivo adjunto completo".into())
                })? {
                    if buffer.len() + chunk.len() > MAX_PHOTO_BYTES {
                        return Err(AppError::BadRequest(
                            "La imagen excede el límite máximo de 10 MB".into(),
                        ));
                    }
                    buffer.extend_from_slice(&chunk);
                }
                if !buffer.is_empty() {
                    file_bytes = Some(buffer);
                }
            }
            _ => {}
        }
    }

    let raw_bytes = file_bytes
        .ok_or_else(|| AppError::BadRequest("Falta una imagen válida en el campo 'file'".into()))?;

    // Validar estado del lavado, unicidad de photo_id y límite de 4 fotos ANTES de tocar el disco
    state
        .db
        .validate_photo_upload_preconditions(&canonical_wash_id, &photo_id)
        .await?;

    // E + M5: Acotar decodificación/recompresión concurrente a máx. 4 imágenes simultáneas
    let decode_permit = tokio::time::timeout(
        Duration::from_secs(15),
        state.image_semaphore.clone().acquire_owned(),
    )
    .await
    .map_err(|_| {
        AppError::ServiceUnavailable(
            "Servidor ocupado procesando imágenes, reintenta en unos segundos".into(),
        )
    })?
    .map_err(|_| AppError::Internal("Semáforo de imágenes cerrado".into()))?;

    let clean_jpeg = tokio::task::spawn_blocking(move || sanitize_and_reencode_jpeg(raw_bytes))
        .await
        .map_err(|e| AppError::Internal(format!("Fallo en tarea de imagen: {e}")))??;
    drop(decode_permit);

    let wash_folder = state.config.uploads_dir.join(&canonical_wash_id);
    tokio::fs::create_dir_all(&wash_folder).await?;

    let filename = format!("{}_{}.jpg", stage, photo_id);
    let disk_path = wash_folder.join(&filename);

    // C3: create_new(true) impide a nivel sistema operativo sobrescribir cualquier evidencia existente
    let mut file = match tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&disk_path)
        .await
    {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(AppError::Conflict(
                "La evidencia fotográfica ya existe y no puede sobrescribirse".into(),
            ));
        }
        Err(e) => return Err(AppError::Io(e)),
    };

    if let Err(e) = async {
        file.write_all(&clean_jpeg).await?;
        file.flush().await
    }
    .await
    {
        let _ = tokio::fs::remove_file(&disk_path).await;
        return Err(AppError::Io(e));
    }
    drop(file);

    let public_url = format!("/uploads/{}/{}", canonical_wash_id, filename);
    let wash = match state
        .db
        .insert_photo(
            &canonical_wash_id,
            &photo_id,
            &stage,
            &public_url,
            worker.device_id.as_deref(),
        )
        .await
    {
        Ok(w) => w,
        Err(err) => {
            let _ = tokio::fs::remove_file(&disk_path).await;
            return Err(err);
        }
    };

    let actor_id = worker
        .device_id
        .as_deref()
        .unwrap_or(&worker.device_name);
    let ip_str = ip.to_string();
    let details = format!("photo_id={photo_id} stage={stage}");
    state
        .audit(AuditEntry {
            actor_type: "WORKER_DEVICE",
            actor_id,
            action: "PHOTO_UPLOADED",
            target_id: Some(&canonical_wash_id),
            client_ip: &ip_str,
            details: Some(&details),
        })
        .await;

    state.broadcast_wash_event("photo_uploaded", wash.clone());

    Ok(Json(wash))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;
    use image::{ImageBuffer, Rgb};

    #[test]
    fn timestamp_window_enforces_plus_minus_24h() {
        let now = Utc::now().to_rfc3339();
        assert!(validate_timestamp_within_24h(Some(&now), "created_at").is_ok());

        let too_old = (Utc::now() - Duration::hours(26)).to_rfc3339();
        assert!(validate_timestamp_within_24h(Some(&too_old), "created_at").is_err());

        let too_future = (Utc::now() + Duration::hours(26)).to_rfc3339();
        assert!(validate_timestamp_within_24h(Some(&too_future), "completed_at").is_err());
    }

    #[test]
    fn image_reencoding_converts_png_to_clean_jpeg() {
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> =
            ImageBuffer::from_fn(32, 32, |x, y| Rgb([(x * 4) as u8, (y * 4) as u8, 128]));
        let mut png_bytes = Vec::new();
        img.write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .expect("encode test png");

        let clean = sanitize_and_reencode_jpeg(png_bytes).expect("reencode clean jpeg");
        assert!(clean.starts_with(&[0xFF, 0xD8, 0xFF]));
    }
}
