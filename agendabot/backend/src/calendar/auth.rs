use crate::error::AppError;
use std::sync::{Arc, Mutex};
use yup_oauth2::{read_service_account_key, ServiceAccountAuthenticator};

pub struct GoogleAuth {
    // Armazena o authenticator em um Arc para que CalendarClient possa ser Clone
    inner: Arc<Mutex<AuthInner>>,
}

struct AuthInner {
    key_path: String,
}

impl GoogleAuth {
    pub async fn new(key_path: &str) -> Result<Self, AppError> {
        // Valida que o arquivo existe
        if !std::path::Path::new(key_path).exists() {
            return Err(AppError::Calendar(format!(
                "Service account key não encontrado em: {}",
                key_path
            )));
        }

        Ok(Self {
            inner: Arc::new(Mutex::new(AuthInner {
                key_path: key_path.to_string(),
            })),
        })
    }

    pub async fn access_token(&self) -> Result<String, AppError> {
        let key_path = {
            let inner = self.inner.lock().map_err(|e| {
                AppError::Calendar(format!("Lock poisoned: {}", e))
            })?;
            inner.key_path.clone()
        };

        let sa_key = read_service_account_key(&key_path).await.map_err(|e| {
            AppError::Calendar(format!("Falha ao ler service account key: {}", e))
        })?;

        let auth = ServiceAccountAuthenticator::builder(sa_key)
            .build()
            .await
            .map_err(|e| AppError::Calendar(format!("Falha ao criar autenticador: {}", e)))?;

        let scopes = &["https://www.googleapis.com/auth/calendar"];
        let token = auth.token(scopes).await.map_err(|e| {
            AppError::Calendar(format!("Falha ao obter token: {}", e))
        })?;

        token
            .token()
            .map(|t| t.to_string())
            .ok_or_else(|| AppError::Calendar("Token inválido ou expirado".to_string()))
    }
}

impl Clone for GoogleAuth {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}
