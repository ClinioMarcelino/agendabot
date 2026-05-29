use chrono::{Duration, Utc};
use tracing::{error, info};

use crate::domain::{AgendamentoStatus, EstadoConversa};
use crate::fsm::templates;
use crate::AppState;

pub async fn executar_ciclo(state: &AppState) {
    let agora = Utc::now();
    let janela_fim = agora + Duration::hours(state.config.reminder_hours_before);

    let agendamentos = match crate::db::buscar_proximos_agendamentos(
        &state.db,
        agora,
        janela_fim,
        AgendamentoStatus::Pendente.as_str(),
    )
    .await
    {
        Ok(list) => list,
        Err(e) => {
            error!("Worker de lembretes: falha ao buscar agendamentos: {}", e);
            return;
        }
    };

    info!(
        "Worker de lembretes: {} agendamento(s) a notificar",
        agendamentos.len()
    );

    for ag in agendamentos {
        // Busca o paciente pelo ID do agendamento
        let paciente = match sqlx::query_as::<_, crate::domain::Paciente>(
            "SELECT id, profissional_id, numero_whatsapp, nome, criado_em \
             FROM paciente WHERE id = $1",
        )
        .bind(ag.paciente_id)
        .fetch_optional(&state.db)
        .await
        {
            Ok(Some(p)) => p,
            Ok(None) => {
                error!(agendamento_id = %ag.id, "Paciente não encontrado para agendamento");
                continue;
            }
            Err(e) => {
                error!(agendamento_id = %ag.id, "Erro ao buscar paciente: {}", e);
                continue;
            }
        };

        let mensagem = templates::formatar_lembrete(&ag, &state.config.agenda_timezone);

        match state
            .evolution
            .send_text(&paciente.numero_whatsapp, &mensagem)
            .await
        {
            Ok(_) => {
                if let Err(e) = crate::db::atualizar_status_agendamento(
                    &state.db,
                    ag.id,
                    AgendamentoStatus::LembreteEnviado,
                )
                .await
                {
                    error!(agendamento_id = %ag.id, "Erro ao atualizar status para LEMBRETE_ENVIADO: {}", e);
                    continue;
                }

                if let Err(e) = crate::db::set_estado_conversa(
                    &state.db,
                    paciente.id,
                    &EstadoConversa::AguardandoConfirmacaoLembrete,
                )
                .await
                {
                    error!(paciente_id = %paciente.id, "Erro ao setar estado de lembrete: {}", e);
                }

                if let Err(e) = crate::db::set_dados_temporarios(
                    &state.db,
                    paciente.id,
                    serde_json::json!({ "agendamento_id": ag.id.to_string() }),
                )
                .await
                {
                    error!(paciente_id = %paciente.id, "Erro ao setar dados temporários: {}", e);
                }

                info!(
                    agendamento_id = %ag.id,
                    paciente_id = %paciente.id,
                    "Lembrete enviado com sucesso"
                );
            }
            Err(e) => {
                error!(
                    agendamento_id = %ag.id,
                    paciente_numero = %paciente.numero_whatsapp,
                    "Falha ao enviar lembrete: {}",
                    e
                );
            }
        }
    }
}
