use crate::calendar::Slot;
use crate::domain::{AgendamentoStatus, EstadoConversa, Paciente};
use crate::error::AppError;
use crate::AppState;
use chrono::DateTime;
use serde_json::json;
use uuid::Uuid;

use super::intent::{classificar, Intencao};
use super::templates;

pub async fn handle_inicio(
    _texto: &str,
    _paciente: &Paciente,
    _state: &AppState,
) -> Result<(EstadoConversa, String), AppError> {
    Ok((
        EstadoConversa::ColetandoNome,
        templates::BOAS_VINDAS_PEDIR_NOME.to_string(),
    ))
}

pub async fn handle_coletando_nome(
    texto: &str,
    paciente: &Paciente,
    state: &AppState,
) -> Result<(EstadoConversa, String), AppError> {
    let nome = texto.trim();
    if nome.is_empty() {
        return Ok((
            EstadoConversa::ColetandoNome,
            templates::BOAS_VINDAS_PEDIR_NOME.to_string(),
        ));
    }

    crate::db::set_dados_temporarios(
        &state.db,
        paciente.id,
        json!({ "nome_temp": nome }),
    )
    .await?;

    Ok((EstadoConversa::ColetandoCpf, templates::PEDIR_CPF.to_string()))
}

pub async fn handle_coletando_cpf(
    texto: &str,
    paciente: &Paciente,
    state: &AppState,
) -> Result<(EstadoConversa, String), AppError> {
    let cpf_raw: String = texto.chars().filter(|c| c.is_ascii_digit()).collect();

    if cpf_raw.len() != 11 {
        return Ok((
            EstadoConversa::ColetandoCpf,
            templates::CPF_INVALIDO.to_string(),
        ));
    }

    let dados = crate::db::get_dados_temporarios(&state.db, paciente.id).await?;
    let nome = dados
        .as_ref()
        .and_then(|d| d.get("nome_temp"))
        .and_then(|v| v.as_str())
        .unwrap_or("Paciente")
        .to_string();

    // Salva nome + CPF; retorna o paciente_id efetivo (pode trocar se CPF já existe)
    let paciente_id_efetivo =
        crate::db::atualizar_nome_e_cpf(&state.db, paciente.id, &nome, &cpf_raw).await?;

    // Atualiza o estado da conversa para o paciente_id correto se houve merge
    if paciente_id_efetivo != paciente.id {
        crate::db::set_dados_temporarios(&state.db, paciente_id_efetivo, serde_json::Value::Null)
            .await
            .ok();
    }

    crate::db::limpar_dados_temporarios(&state.db, paciente.id).await.ok();

    Ok((EstadoConversa::Menu, templates::CADASTRO_CONCLUIDO.to_string()))
}

pub async fn handle_menu(
    texto: &str,
    paciente: &Paciente,
    state: &AppState,
) -> Result<(EstadoConversa, String), AppError> {
    let intencao = classificar(texto);

    match intencao {
        Intencao::Agendar | Intencao::EscolherOpcao(1) => {
            let slots = state
                .calendar
                .calcular_slots_livres(&state.config, &state.config.google_calendar_id, 7)
                .await?;

            if slots.is_empty() {
                return Ok((EstadoConversa::Menu, templates::SEM_HORARIOS.to_string()));
            }

            let slots_exibidos: Vec<Slot> = slots.into_iter().take(5).collect();

            let slots_json: Vec<serde_json::Value> = slots_exibidos
                .iter()
                .map(|s| {
                    json!({
                        "inicio": s.inicio.to_rfc3339(),
                        "fim": s.fim.to_rfc3339(),
                    })
                })
                .collect();

            crate::db::set_dados_temporarios(
                &state.db,
                paciente.id,
                json!({ "slots_exibidos": slots_json }),
            )
            .await?;

            let mensagem = templates::formatar_lista_horarios(&slots_exibidos, &state.config.agenda_timezone);
            Ok((EstadoConversa::EscolhendoHorario, mensagem))
        }

        Intencao::Cancelar | Intencao::EscolherOpcao(2) => {
            let agendamento =
                crate::db::buscar_proximo_agendamento_paciente(&state.db, paciente.id).await?;

            match agendamento {
                None => Ok((
                    EstadoConversa::Menu,
                    templates::SEM_AGENDAMENTO_PARA_CANCELAR.to_string(),
                )),
                Some(ag) => {
                    crate::db::set_dados_temporarios(
                        &state.db,
                        paciente.id,
                        json!({ "agendamento_id": ag.id.to_string() }),
                    )
                    .await?;
                    let msg = templates::formatar_confirmacao_cancelamento(&ag, &state.config.agenda_timezone);
                    Ok((EstadoConversa::AguardandoCancelamento, msg))
                }
            }
        }

        _ => Ok((EstadoConversa::Menu, templates::MENU_OPCAO_INVALIDA.to_string())),
    }
}

pub async fn handle_escolhendo_horario(
    texto: &str,
    paciente: &Paciente,
    state: &AppState,
) -> Result<(EstadoConversa, String), AppError> {
    let intencao = classificar(texto);

    match intencao {
        Intencao::Cancelar | Intencao::Negar => {
            crate::db::limpar_dados_temporarios(&state.db, paciente.id).await?;
            return Ok((
                EstadoConversa::Menu,
                templates::OPERACAO_CANCELADA_MENU.to_string(),
            ));
        }
        Intencao::EscolherOpcao(n) if n >= 1 => {
            let dados = crate::db::get_dados_temporarios(&state.db, paciente.id).await?;

            let slots_json = dados
                .as_ref()
                .and_then(|d| d.get("slots_exibidos"))
                .and_then(|s| s.as_array())
                .cloned()
                .unwrap_or_default();

            let idx = (n - 1) as usize;
            if idx >= slots_json.len() {
                return Ok((
                    EstadoConversa::EscolhendoHorario,
                    templates::OPCAO_INVALIDA_ESCOLHA_NOVAMENTE.to_string(),
                ));
            }

            let slot_json = &slots_json[idx];
            let inicio_str = slot_json
                .get("inicio")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let fim_str = slot_json
                .get("fim")
                .and_then(|v| v.as_str())
                .unwrap_or_default();

            let inicio = DateTime::parse_from_rfc3339(inicio_str)
                .map(|dt| dt.with_timezone(&chrono::Utc))
                .map_err(|_| AppError::Internal("Data de início inválida".to_string()))?;
            let fim = DateTime::parse_from_rfc3339(fim_str)
                .map(|dt| dt.with_timezone(&chrono::Utc))
                .map_err(|_| AppError::Internal("Data de fim inválida".to_string()))?;

            let slot_escolhido = Slot { inicio, fim };

            let mut dados_atualizados = dados.unwrap_or(json!({}));
            dados_atualizados["slot_escolhido"] = json!({
                "inicio": slot_escolhido.inicio.to_rfc3339(),
                "fim": slot_escolhido.fim.to_rfc3339(),
            });
            crate::db::set_dados_temporarios(&state.db, paciente.id, dados_atualizados).await?;

            let mensagem = templates::formatar_confirmacao_agendamento(
                &slot_escolhido,
                &state.config.agenda_timezone,
            );
            Ok((EstadoConversa::Confirmando, mensagem))
        }
        _ => Ok((
            EstadoConversa::EscolhendoHorario,
            templates::ESCOLHA_NUMERO_VALIDO.to_string(),
        )),
    }
}

pub async fn handle_confirmando(
    texto: &str,
    paciente: &Paciente,
    state: &AppState,
) -> Result<(EstadoConversa, String), AppError> {
    let intencao = classificar(texto);

    match intencao {
        Intencao::Negar | Intencao::Cancelar => {
            crate::db::limpar_dados_temporarios(&state.db, paciente.id).await?;
            return Ok((
                EstadoConversa::Menu,
                templates::OPERACAO_CANCELADA_MENU.to_string(),
            ));
        }

        Intencao::Confirmar => {
            let dados = crate::db::get_dados_temporarios(&state.db, paciente.id).await?;

            let slot_json = dados
                .as_ref()
                .and_then(|d| d.get("slot_escolhido"))
                .cloned()
                .ok_or_else(|| AppError::Internal("Slot escolhido não encontrado nos dados temporários".to_string()))?;

            let inicio_str = slot_json
                .get("inicio")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let fim_str = slot_json
                .get("fim")
                .and_then(|v| v.as_str())
                .unwrap_or_default();

            let inicio = DateTime::parse_from_rfc3339(inicio_str)
                .map(|dt| dt.with_timezone(&chrono::Utc))
                .map_err(|_| AppError::Internal("Data inválida".to_string()))?;
            let fim = DateTime::parse_from_rfc3339(fim_str)
                .map(|dt| dt.with_timezone(&chrono::Utc))
                .map_err(|_| AppError::Internal("Data inválida".to_string()))?;

            let slot = Slot { inicio, fim };
            let slot_key = slot.chave();

            // Tentar obter lock do slot (TTL 30s)
            let mut redis = state.redis.clone();
            let obteve_lock = crate::cache::lock_slot(&mut redis, &slot_key, 30).await?;

            if !obteve_lock {
                return Ok((
                    EstadoConversa::Menu,
                    templates::HORARIO_INDISPONIVEL_ESCOLHA_OUTRO.to_string(),
                ));
            }

            // Verificação final de disponibilidade
            let disponivel = state
                .calendar
                .verificar_slot_livre(&slot, &state.config.google_calendar_id, &state.config.agenda_timezone)
                .await
                .unwrap_or(false);

            if !disponivel {
                crate::cache::unlock_slot(&mut redis, &slot_key).await.ok();
                crate::db::limpar_dados_temporarios(&state.db, paciente.id).await?;
                return Ok((
                    EstadoConversa::Menu,
                    templates::HORARIO_INDISPONIVEL_ESCOLHA_OUTRO.to_string(),
                ));
            }

            // Criar evento no Google Calendar
            let event_id_result = state
                .calendar
                .criar_evento(
                    &slot,
                    paciente.nome.as_deref(),
                    &state.config.google_calendar_id,
                    &state.config.agenda_timezone,
                )
                .await;

            crate::cache::unlock_slot(&mut redis, &slot_key).await.ok();

            match event_id_result {
                Err(e) => {
                    tracing::error!("Falha ao criar evento no Calendar: {}", e);
                    Ok((
                        EstadoConversa::Confirmando,
                        templates::ERRO_TECNICO_TENTE_NOVAMENTE.to_string(),
                    ))
                }
                Ok(event_id) => {
                    crate::db::inserir_agendamento(
                        &state.db,
                        paciente.id,
                        state.config.profissional_id,
                        &event_id,
                        slot.inicio,
                    )
                    .await?;

                    crate::db::limpar_dados_temporarios(&state.db, paciente.id).await?;

                    let msg = templates::formatar_agendamento_confirmado(&slot, &state.config.agenda_timezone);
                    Ok((EstadoConversa::Agendado, msg))
                }
            }
        }

        _ => Ok((
            EstadoConversa::Confirmando,
            templates::CONFIRME_SIM_OU_NAO.to_string(),
        )),
    }
}

pub async fn handle_agendado(
    texto: &str,
    paciente: &Paciente,
    state: &AppState,
) -> Result<(EstadoConversa, String), AppError> {
    let intencao = classificar(texto);
    match intencao {
        Intencao::Cancelar | Intencao::EscolherOpcao(2) => {
            handle_menu("cancelar", paciente, state).await
        }
        _ => Ok((EstadoConversa::Agendado, templates::JA_AGENDADO.to_string())),
    }
}

pub async fn handle_lembrete(
    texto: &str,
    paciente: &Paciente,
    state: &AppState,
) -> Result<(EstadoConversa, String), AppError> {
    let intencao = classificar(texto);
    let dados = crate::db::get_dados_temporarios(&state.db, paciente.id).await?;

    let agendamento_id = dados
        .as_ref()
        .and_then(|d| d.get("agendamento_id"))
        .and_then(|v| v.as_str())
        .and_then(|s| s.parse::<Uuid>().ok());

    match (intencao, agendamento_id) {
        (Intencao::Confirmar | Intencao::EscolherOpcao(1), Some(id)) => {
            crate::db::atualizar_status_agendamento(&state.db, id, AgendamentoStatus::Confirmado)
                .await?;
            crate::db::limpar_dados_temporarios(&state.db, paciente.id).await?;
            Ok((EstadoConversa::Agendado, templates::CONSULTA_CONFIRMADA.to_string()))
        }

        (Intencao::Negar | Intencao::Cancelar | Intencao::EscolherOpcao(2), Some(id)) => {
            if let Some(ag) = crate::db::buscar_agendamento_por_id(&state.db, id).await? {
                state
                    .calendar
                    .cancelar_evento(&ag.event_id_google, &state.config.google_calendar_id)
                    .await
                    .ok();
                crate::db::atualizar_status_agendamento(&state.db, id, AgendamentoStatus::Cancelado)
                    .await?;
            }
            crate::db::limpar_dados_temporarios(&state.db, paciente.id).await?;
            Ok((EstadoConversa::Menu, templates::CONSULTA_CANCELADA.to_string()))
        }

        _ => Ok((
            EstadoConversa::AguardandoConfirmacaoLembrete,
            templates::RESPONDA_1_OU_2.to_string(),
        )),
    }
}

pub async fn handle_cancelamento(
    texto: &str,
    paciente: &Paciente,
    state: &AppState,
) -> Result<(EstadoConversa, String), AppError> {
    let intencao = classificar(texto);
    let dados = crate::db::get_dados_temporarios(&state.db, paciente.id).await?;

    let agendamento_id = dados
        .as_ref()
        .and_then(|d| d.get("agendamento_id"))
        .and_then(|v| v.as_str())
        .and_then(|s| s.parse::<Uuid>().ok());

    match (intencao, agendamento_id) {
        (Intencao::Confirmar, Some(id)) => {
            if let Some(ag) = crate::db::buscar_agendamento_por_id(&state.db, id).await? {
                state
                    .calendar
                    .cancelar_evento(&ag.event_id_google, &state.config.google_calendar_id)
                    .await
                    .ok();
                crate::db::atualizar_status_agendamento(&state.db, id, AgendamentoStatus::Cancelado)
                    .await?;
            }
            crate::db::limpar_dados_temporarios(&state.db, paciente.id).await?;
            Ok((EstadoConversa::Menu, templates::CONSULTA_CANCELADA.to_string()))
        }

        (Intencao::Negar, _) => {
            crate::db::limpar_dados_temporarios(&state.db, paciente.id).await?;
            Ok((
                EstadoConversa::Menu,
                templates::OPERACAO_CANCELADA_MENU.to_string(),
            ))
        }

        _ => Ok((
            EstadoConversa::AguardandoCancelamento,
            templates::CONFIRME_SIM_OU_NAO.to_string(),
        )),
    }
}

pub async fn handle_escalonado(
    _texto: &str,
    _paciente: &Paciente,
    _state: &AppState,
) -> Result<(EstadoConversa, String), AppError> {
    Ok((EstadoConversa::Escalonado, templates::ESCALONADO.to_string()))
}
