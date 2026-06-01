use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EstadoConversa {
    Inicio,
    ColetandoNome,
    ColetandoCpf,
    Menu,
    EscolhendoHorario,
    Confirmando,
    Agendado,
    AguardandoConfirmacaoLembrete,
    AguardandoCancelamento,
    Escalonado,
}

impl EstadoConversa {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Inicio => "INICIO",
            Self::ColetandoNome => "COLETANDO_NOME",
            Self::ColetandoCpf => "COLETANDO_CPF",
            Self::Menu => "MENU",
            Self::EscolhendoHorario => "ESCOLHENDO_HORARIO",
            Self::Confirmando => "CONFIRMANDO",
            Self::Agendado => "AGENDADO",
            Self::AguardandoConfirmacaoLembrete => "AGUARDANDO_CONFIRMACAO_LEMBRETE",
            Self::AguardandoCancelamento => "AGUARDANDO_CANCELAMENTO",
            Self::Escalonado => "ESCALONADO",
        }
    }

    pub fn from_str_val(s: &str) -> Self {
        match s {
            "COLETANDO_NOME" => Self::ColetandoNome,
            "COLETANDO_CPF" => Self::ColetandoCpf,
            "MENU" => Self::Menu,
            "ESCOLHENDO_HORARIO" => Self::EscolhendoHorario,
            "CONFIRMANDO" => Self::Confirmando,
            "AGENDADO" => Self::Agendado,
            "AGUARDANDO_CONFIRMACAO_LEMBRETE" => Self::AguardandoConfirmacaoLembrete,
            "AGUARDANDO_CANCELAMENTO" => Self::AguardandoCancelamento,
            "ESCALONADO" => Self::Escalonado,
            _ => Self::Inicio,
        }
    }
}

impl std::fmt::Display for EstadoConversa {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Debug, Clone)]
pub struct ConversaEstado {
    pub paciente_id: Uuid,
    pub estado: EstadoConversa,
    pub dados_temporarios: Option<serde_json::Value>,
    pub atualizado_em: DateTime<Utc>,
}
