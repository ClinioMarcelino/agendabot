use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};
use tracing::{info, warn, error};

use crate::evolution::{deve_processar, extrair_numero, extrair_texto, WebhookPayload};
use crate::AppState;

pub async fn webhook_handler(
    State(state): State<AppState>,
    Json(payload): Json<WebhookPayload>,
) -> impl IntoResponse {
    // Filtro rápido antes de spawnar task
    if !deve_processar(&payload) {
        return StatusCode::OK;
    }

    let numero = extrair_numero(&payload.data.key.remote_jid);
    let texto = match extrair_texto(&payload) {
        Some(t) => t,
        None => return StatusCode::OK,
    };
    let message_id = payload.data.key.id.clone();

    // Responde HTTP 200 imediatamente e processa em background
    tokio::spawn(processar_mensagem(state, numero, texto, message_id));

    StatusCode::OK
}

async fn processar_mensagem(state: AppState, numero: String, texto: String, message_id: String) {
    if let Err(e) = processar_mensagem_inner(&state, &numero, &texto, &message_id).await {
        error!(
            numero = %numero,
            message_id = %message_id,
            "Erro ao processar mensagem: {}",
            e
        );
    }
}

async fn processar_mensagem_inner(
    state: &AppState,
    numero: &str,
    texto: &str,
    message_id: &str,
) -> Result<(), crate::error::AppError> {
    // Idempotência: descartar mensagens duplicadas
    let mut redis = state.redis.clone();
    let e_novo = crate::cache::set_if_not_exists(&mut redis, message_id, 86400).await?;
    if !e_novo {
        warn!(message_id = %message_id, "Mensagem duplicada ignorada");
        return Ok(());
    }

    // Identificar / criar paciente
    let paciente =
        crate::db::upsert_paciente(&state.db, numero, state.config.profissional_id).await?;

    // Carregar estado atual
    let estado_atual = crate::db::get_estado_conversa(&state.db, paciente.id).await?;

    info!(
        paciente_id = %paciente.id,
        estado = %estado_atual,
        message_id = %message_id,
        "Processando mensagem"
    );

    // Log de entrada
    crate::db::inserir_log(
        &state.db,
        paciente.id,
        message_id,
        "ENTRADA",
        texto,
        Some(estado_atual.as_str()),
        None,
    )
    .await
    .ok(); // não falha o fluxo por erro de log

    // Máquina de estados
    let (novo_estado, resposta) =
        crate::fsm::processar(estado_atual.clone(), texto, &paciente, state).await?;

    // Persistir novo estado
    crate::db::set_estado_conversa(&state.db, paciente.id, &novo_estado).await?;

    info!(
        paciente_id = %paciente.id,
        estado_antes = %estado_atual,
        estado_depois = %novo_estado,
        "Transição de estado"
    );

    // Log de saída
    crate::db::inserir_log(
        &state.db,
        paciente.id,
        &format!("{}_resp", message_id),
        "SAIDA",
        &resposta,
        Some(estado_atual.as_str()),
        Some(novo_estado.as_str()),
    )
    .await
    .ok();

    // Enviar resposta ao paciente
    state.evolution.send_text(numero, &resposta).await?;

    Ok(())
}
