mod auth;
mod events;
mod freebusy;
mod slots;
pub mod types;

pub use types::Slot;

use crate::config::Config;
use crate::error::AppError;
use async_trait::async_trait;
use auth::GoogleAuth;
use chrono::Utc;
use reqwest::Client;

#[async_trait]
pub trait CalendarService: Send + Sync {
    async fn calcular_slots_livres(
        &self,
        config: &Config,
        calendar_id: &str,
        dias: i64,
    ) -> Result<Vec<Slot>, AppError>;

    async fn verificar_slot_livre(
        &self,
        slot: &Slot,
        calendar_id: &str,
        timezone: &str,
    ) -> Result<bool, AppError>;

    async fn criar_evento(
        &self,
        slot: &Slot,
        nome_paciente: Option<&str>,
        calendar_id: &str,
        timezone: &str,
    ) -> Result<String, AppError>;

    async fn cancelar_evento(&self, event_id: &str, calendar_id: &str) -> Result<(), AppError>;
}

pub struct CalendarClient {
    http: Client,
    auth: GoogleAuth,
}

impl CalendarClient {
    pub async fn new(service_account_key_path: &str) -> Result<Self, AppError> {
        let auth = GoogleAuth::new(service_account_key_path).await?;
        Ok(Self {
            http: Client::new(),
            auth,
        })
    }
}

#[async_trait]
impl CalendarService for CalendarClient {
    async fn calcular_slots_livres(
        &self,
        config: &Config,
        calendar_id: &str,
        dias: i64,
    ) -> Result<Vec<Slot>, AppError> {
        let agora = Utc::now();
        let fim = agora + chrono::Duration::days(dias);

        let periodos_ocupados = freebusy::consultar_freebusy(
            &self.http,
            &self.auth,
            calendar_id,
            agora,
            fim,
            &config.agenda_timezone,
        )
        .await?;

        slots::calcular_slots_livres(config, &periodos_ocupados, agora, dias)
    }

    async fn verificar_slot_livre(
        &self,
        slot: &Slot,
        calendar_id: &str,
        timezone: &str,
    ) -> Result<bool, AppError> {
        let periodos = freebusy::consultar_freebusy(
            &self.http,
            &self.auth,
            calendar_id,
            slot.inicio,
            slot.fim,
            timezone,
        )
        .await?;

        let livre = !periodos
            .iter()
            .any(|p| slot.inicio < p.end && slot.fim > p.start);

        Ok(livre)
    }

    async fn criar_evento(
        &self,
        slot: &Slot,
        nome_paciente: Option<&str>,
        calendar_id: &str,
        timezone: &str,
    ) -> Result<String, AppError> {
        events::criar_evento(&self.http, &self.auth, slot, nome_paciente, calendar_id, timezone)
            .await
    }

    async fn cancelar_evento(&self, event_id: &str, calendar_id: &str) -> Result<(), AppError> {
        events::cancelar_evento(&self.http, &self.auth, event_id, calendar_id).await
    }
}
