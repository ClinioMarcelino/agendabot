use crate::domain::{Agendamento, AgendamentoStatus};
use crate::error::AppError;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

pub async fn inserir_agendamento(
    pool: &PgPool,
    paciente_id: Uuid,
    profissional_id: Uuid,
    event_id_google: &str,
    consulta_em: DateTime<Utc>,
) -> Result<Agendamento, AppError> {
    let ag = sqlx::query_as::<_, Agendamento>(
        r#"
        INSERT INTO agendamento (paciente_id, profissional_id, event_id_google, consulta_em)
        VALUES ($1, $2, $3, $4)
        RETURNING id, paciente_id, profissional_id, event_id_google, consulta_em,
                  status, origem, criado_em, atualizado_em
        "#,
    )
    .bind(paciente_id)
    .bind(profissional_id)
    .bind(event_id_google)
    .bind(consulta_em)
    .fetch_one(pool)
    .await?;

    Ok(ag)
}

pub async fn atualizar_status_agendamento(
    pool: &PgPool,
    agendamento_id: Uuid,
    status: AgendamentoStatus,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE agendamento SET status = $1, atualizado_em = NOW() WHERE id = $2",
    )
    .bind(status.as_str())
    .bind(agendamento_id)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn buscar_proximos_agendamentos(
    pool: &PgPool,
    inicio: DateTime<Utc>,
    fim: DateTime<Utc>,
    status: &str,
) -> Result<Vec<Agendamento>, AppError> {
    let ags = sqlx::query_as::<_, Agendamento>(
        r#"
        SELECT id, paciente_id, profissional_id, event_id_google, consulta_em,
               status, origem, criado_em, atualizado_em
        FROM agendamento
        WHERE status = $1 AND consulta_em BETWEEN $2 AND $3
        ORDER BY consulta_em
        "#,
    )
    .bind(status)
    .bind(inicio)
    .bind(fim)
    .fetch_all(pool)
    .await?;

    Ok(ags)
}

pub async fn buscar_agendamento_por_id(
    pool: &PgPool,
    id: Uuid,
) -> Result<Option<Agendamento>, AppError> {
    let ag = sqlx::query_as::<_, Agendamento>(
        r#"
        SELECT id, paciente_id, profissional_id, event_id_google, consulta_em,
               status, origem, criado_em, atualizado_em
        FROM agendamento WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    Ok(ag)
}

pub async fn buscar_proximo_agendamento_paciente(
    pool: &PgPool,
    paciente_id: Uuid,
) -> Result<Option<Agendamento>, AppError> {
    let ag = sqlx::query_as::<_, Agendamento>(
        r#"
        SELECT id, paciente_id, profissional_id, event_id_google, consulta_em,
               status, origem, criado_em, atualizado_em
        FROM agendamento
        WHERE paciente_id = $1
          AND consulta_em > NOW()
          AND status NOT IN ('CANCELADO')
        ORDER BY consulta_em
        LIMIT 1
        "#,
    )
    .bind(paciente_id)
    .fetch_optional(pool)
    .await?;

    Ok(ag)
}
