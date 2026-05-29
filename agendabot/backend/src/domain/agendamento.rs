use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Agendamento {
    pub id: Uuid,
    pub paciente_id: Uuid,
    pub profissional_id: Uuid,
    pub event_id_google: String,
    pub consulta_em: DateTime<Utc>,
    pub status: String,
    pub origem: String,
    pub criado_em: DateTime<Utc>,
    pub atualizado_em: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AgendamentoStatus {
    Pendente,
    LembreteEnviado,
    Confirmado,
    Cancelado,
}

impl AgendamentoStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pendente => "PENDENTE",
            Self::LembreteEnviado => "LEMBRETE_ENVIADO",
            Self::Confirmado => "CONFIRMADO",
            Self::Cancelado => "CANCELADO",
        }
    }
}

impl std::fmt::Display for AgendamentoStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}
