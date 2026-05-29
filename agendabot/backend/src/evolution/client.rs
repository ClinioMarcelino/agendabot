use crate::error::AppError;
use reqwest::Client;
use super::types::SendTextRequest;

pub struct EvolutionClient {
    http: Client,
    base_url: String,
    api_key: String,
    instance: String,
}

impl EvolutionClient {
    pub fn new(base_url: String, api_key: String, instance: String) -> Self {
        Self {
            http: Client::new(),
            base_url,
            api_key,
            instance,
        }
    }

    pub async fn send_text(&self, numero: &str, texto: &str) -> Result<(), AppError> {
        let url = format!("{}/message/sendText/{}", self.base_url, self.instance);

        let body = SendTextRequest {
            number: numero.to_string(),
            text: texto.to_string(),
        };

        let response = self
            .http
            .post(&url)
            .header("apikey", &self.api_key)
            .json(&body)
            .send()
            .await
            .map_err(AppError::External)?;

        if !response.status().is_success() {
            let status = response.status();
            let body_text = response.text().await.unwrap_or_default();
            return Err(AppError::Evolution(format!(
                "Falha ao enviar mensagem. Status: {}. Body: {}",
                status, body_text
            )));
        }

        Ok(())
    }
}
