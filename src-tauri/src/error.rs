use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A message meant to be shown to the user as-is.
    #[error("{0}")]
    Msg(String),
    #[error("Błąd pliku: {0}")]
    Io(#[from] std::io::Error),
    #[error("Błąd sieci: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Błąd danych: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Błąd bazy danych: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("Błąd archiwum: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("Anulowano")]
    Cancelled,
}

impl Error {
    pub fn msg(m: impl Into<String>) -> Self {
        Error::Msg(m.into())
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;
