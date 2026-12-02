use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("entrada inválida: {0}")]
    Invalid(String),
    #[error("catálogo inválido em {file}: {reason}")]
    Catalog { file: String, reason: String },
    #[error("erro de E/S: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON inválido: {0}")]
    Json(#[from] serde_json::Error),
}

pub type CoreResult<T> = Result<T, CoreError>;
