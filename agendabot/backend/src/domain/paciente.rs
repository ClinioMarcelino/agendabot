use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Paciente {
    pub id: Uuid,
    pub profissional_id: Uuid,
    pub numero_whatsapp: String,
    pub nome: Option<String>,
    pub cpf: Option<String>,
    pub criado_em: DateTime<Utc>,
}
