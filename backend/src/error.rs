use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

/// Erreur d'API : un statut HTTP et un message lisible. Les erreurs internes sont journalisées
/// côté serveur et renvoyées au client sous une forme générique (aucune fuite de détails).
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub message: String,
    pub details: Vec<String>,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self { status, message: message.into(), details: vec![] }
    }
    pub fn bad_request(m: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, m)
    }
    pub fn unauthorized() -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "Authentification requise")
    }
    pub fn forbidden(m: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, m)
    }
    pub fn not_found(m: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, m)
    }
    pub fn validation(errors: Vec<String>) -> Self {
        Self { status: StatusCode::UNPROCESSABLE_ENTITY, message: "Configuration invalide".into(), details: errors }
    }
    pub fn internal(e: impl std::fmt::Display) -> Self {
        tracing::error!("erreur interne API : {e}");
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "Erreur interne du serveur")
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        ApiError::internal(format!("{e:#}"))
    }
}

impl From<String> for ApiError {
    /// Les erreurs métier du bot (messages FR destinés à l'utilisateur).
    fn from(m: String) -> Self {
        ApiError::bad_request(m)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message, "details": self.details }))).into_response()
    }
}

pub type ApiResult<T> = Result<T, ApiError>;
