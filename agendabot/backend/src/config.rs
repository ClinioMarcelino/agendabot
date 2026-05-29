use anyhow::Context;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Config {
    pub evolution_base_url: String,
    pub evolution_api_key: String,
    pub evolution_instance: String,
    pub google_service_account_key_path: String,
    pub google_calendar_id: String,
    pub database_url: String,
    pub redis_url: String,
    pub webhook_secret: Option<String>,
    pub server_port: u16,
    pub agenda_timezone: String,
    pub agenda_slot_duration_minutes: i64,
    pub reminder_hours_before: i64,
    pub profissional_id: Uuid,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            evolution_base_url: std::env::var("EVOLUTION_BASE_URL")
                .context("EVOLUTION_BASE_URL não configurado")?,
            evolution_api_key: std::env::var("EVOLUTION_API_KEY")
                .context("EVOLUTION_API_KEY não configurado")?,
            evolution_instance: std::env::var("EVOLUTION_INSTANCE")
                .context("EVOLUTION_INSTANCE não configurado")?,
            google_service_account_key_path: std::env::var("GOOGLE_SERVICE_ACCOUNT_KEY_PATH")
                .unwrap_or_else(|_| "/secrets/google-sa.json".to_string()),
            google_calendar_id: std::env::var("GOOGLE_CALENDAR_ID")
                .context("GOOGLE_CALENDAR_ID não configurado")?,
            database_url: std::env::var("DATABASE_URL")
                .context("DATABASE_URL não configurado")?,
            redis_url: std::env::var("REDIS_URL")
                .unwrap_or_else(|_| "redis://redis:6379".to_string()),
            webhook_secret: std::env::var("WEBHOOK_SECRET").ok(),
            server_port: std::env::var("SERVER_PORT")
                .unwrap_or_else(|_| "3000".to_string())
                .parse()
                .context("SERVER_PORT deve ser um número válido")?,
            agenda_timezone: std::env::var("AGENDA_TIMEZONE")
                .unwrap_or_else(|_| "America/Sao_Paulo".to_string()),
            agenda_slot_duration_minutes: std::env::var("AGENDA_SLOT_DURATION_MINUTES")
                .unwrap_or_else(|_| "30".to_string())
                .parse()
                .context("AGENDA_SLOT_DURATION_MINUTES deve ser um número")?,
            reminder_hours_before: std::env::var("REMINDER_HOURS_BEFORE")
                .unwrap_or_else(|_| "24".to_string())
                .parse()
                .context("REMINDER_HOURS_BEFORE deve ser um número")?,
            profissional_id: std::env::var("PROFISSIONAL_ID")
                .unwrap_or_else(|_| "00000000-0000-0000-0000-000000000000".to_string())
                .parse::<Uuid>()
                .context("PROFISSIONAL_ID deve ser um UUID válido")?,
        })
    }
}
