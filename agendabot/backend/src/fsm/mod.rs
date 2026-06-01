mod intent;
mod states;
pub mod templates;

pub use intent::{classificar, Intencao};

use crate::domain::{EstadoConversa, Paciente};
use crate::error::AppError;
use crate::AppState;

pub async fn processar(
    estado: EstadoConversa,
    texto: &str,
    paciente: &Paciente,
    state: &AppState,
) -> Result<(EstadoConversa, String), AppError> {
    // Verificação global: escalonamento para atendente em qualquer estado
    if matches!(classificar(texto), Intencao::Atendente) {
        tracing::info!(paciente_id = %paciente.id, "Escalonamento para atendente solicitado");
        return Ok((EstadoConversa::Escalonado, templates::ESCALONADO.to_string()));
    }

    match estado {
        EstadoConversa::Inicio => states::handle_inicio(texto, paciente, state).await,
        EstadoConversa::ColetandoNome => {
            states::handle_coletando_nome(texto, paciente, state).await
        }
        EstadoConversa::ColetandoCpf => {
            states::handle_coletando_cpf(texto, paciente, state).await
        }
        EstadoConversa::Menu => states::handle_menu(texto, paciente, state).await,
        EstadoConversa::EscolhendoHorario => {
            states::handle_escolhendo_horario(texto, paciente, state).await
        }
        EstadoConversa::Confirmando => states::handle_confirmando(texto, paciente, state).await,
        EstadoConversa::Agendado => states::handle_agendado(texto, paciente, state).await,
        EstadoConversa::AguardandoConfirmacaoLembrete => {
            states::handle_lembrete(texto, paciente, state).await
        }
        EstadoConversa::AguardandoCancelamento => {
            states::handle_cancelamento(texto, paciente, state).await
        }
        EstadoConversa::Escalonado => states::handle_escalonado(texto, paciente, state).await,
    }
}
