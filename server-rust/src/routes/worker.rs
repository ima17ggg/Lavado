use std::sync::Arc;

use axum::{
    extract::{Multipart, Path, State},
    http::HeaderMap,
    Json,
};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{UpsertWashRequest, WashDto},
    state::AppState,
};

const MAX_PHOTO_BYTES: usize = 10 * 1024 * 1024; // 10 MB por imagen
const MAX_TRUCK_NUMBER_LEN: usize = 64;

fn check_worker_api_key(headers: &HeaderMap, state: &AppState) -> Result<(), AppError> {
    if let Some(expected) = state.config.worker_api_key.as_deref() {
        let provided = headers
            .get("x-worker-api-key")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if provided != expected {
            return Err(AppError::Unauthorized(
                "X-Worker-Api-Key inválida o faltante".into(),
            ));
        }
    }
    Ok(())
}

fn parse_uuid(value: &str, field_name: &str) -> Result<String, AppError> {
    Uuid::parse_str(value.trim())
        .map(|u| u.to_string())
        .map_err(|_| AppError::BadRequest(format!("{field_name} debe ser un UUID válido")))
}

fn detect_image_extension(bytes: &[u8]) -> Result<&'static str, AppError> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Ok("jpg")
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Ok("png")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Ok("webp")
    } else {
        Err(AppError::BadRequest(
            "Formato de imagen no permitido (solo JPEG, PNG o WebP reales)".into(),
        ))
    }
}

pub async fn upsert_worker_wash(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(wash_id): Path<String>,
    Json(req): Json<UpsertWashRequest>,
) -> Result<Json<WashDto>, AppError> {
    check_worker_api_key(&headers, &state)?;
    let canonical_wash_id = parse_uuid(&wash_id, "wash_id")?;

    let truck_number = req.truck_number.trim();
    if truck_number.is_empty() || truck_number.len() > MAX_TRUCK_NUMBER_LEN {
        return Err(AppError::BadRequest(
            "El número del camión es obligatorio y debe tener máximo 64 caracteres".into(),
        ));
    }

    let wash = state.db.upsert_wash(&canonical_wash_id, &req).await?;
    state.broadcast_wash_event("wash_upserted", wash.clone());

    Ok(Json(wash))
}

pub async fn upload_worker_photo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(wash_id): Path<String>,
    mut multipart: Multipart,
) -> Result<Json<WashDto>, AppError> {
    check_worker_api_key(&headers, &state)?;
    let canonical_wash_id = parse_uuid(&wash_id, "wash_id")?;

    // Verificar que el registro de lavado exista antes de escribir archivos en disco
    if !state.db.wash_exists(&canonical_wash_id).await? {
        return Err(AppError::NotFound(
            "El lavado indicado no existe; sincroniza primero los datos del camión".into(),
        ));
    }

    let mut photo_id = Uuid::new_v4().to_string();
    let mut stage = String::from("BEFORE");
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Multipart inválido: {e}")))?
    {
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
                while let Some(chunk) = field
                    .chunk()
                    .await
                    .map_err(|e| AppError::BadRequest(format!("Archivo inválido: {e}")))?
                {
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

    let bytes = file_bytes
        .ok_or_else(|| AppError::BadRequest("Falta una imagen válida en el campo 'file'".into()))?;
    let ext = detect_image_extension(&bytes)?;

    let wash_folder = state.config.uploads_dir.join(&canonical_wash_id);
    tokio::fs::create_dir_all(&wash_folder).await?;

    let filename = format!("{}_{}.{}", stage, photo_id, ext);
    let disk_path = wash_folder.join(&filename);
    tokio::fs::write(&disk_path, &bytes).await?;

    let public_url = format!("/uploads/{}/{}", canonical_wash_id, filename);
    let wash = match state
        .db
        .insert_photo(&canonical_wash_id, &photo_id, &stage, &public_url)
        .await
    {
        Ok(w) => w,
        Err(err) => {
            // Limpiar archivo en disco si la inserción en SQL Server falló
            let _ = tokio::fs::remove_file(&disk_path).await;
            return Err(err);
        }
    };

    state.broadcast_wash_event("photo_uploaded", wash.clone());

    Ok(Json(wash))
}
