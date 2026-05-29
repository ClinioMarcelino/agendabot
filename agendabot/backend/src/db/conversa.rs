use crate::domain::EstadoConversa;
use crate::error::AppError;
use sqlx::PgPool;
use uuid::Uuid;

pub async fn get_estado_conversa(
    pool: &PgPool,
    paciente_id: Uuid,
) -> Result<EstadoConversa, AppError> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT estado FROM conversa_estado WHERE paciente_id = $1")
            .bind(paciente_id)
            .fetch_optional(pool)
            .await?;

    Ok(row
        .map(|(s,)| EstadoConversa::from_str_val(&s))
        .unwrap_or(EstadoConversa::Inicio))
}

pub async fn set_estado_conversa(
    pool: &PgPool,
    paciente_id: Uuid,
    estado: &EstadoConversa,
) -> Result<(), AppError> {
    sqlx::query(
        r#"
        INSERT INTO conversa_estado (paciente_id, estado, atualizado_em)
        VALUES ($1, $2, NOW())
        ON CONFLICT (paciente_id)
        DO UPDATE SET estado = EXCLUDED.estado, atualizado_em = NOW()
        "#,
    )
    .bind(paciente_id)
    .bind(estado.as_str())
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn get_dados_temporarios(
    pool: &PgPool,
    paciente_id: Uuid,
) -> Result<Option<serde_json::Value>, AppError> {
    let row: Option<(serde_json::Value,)> = sqlx::query_as(
        "SELECT dados_temporarios FROM conversa_estado WHERE paciente_id = $1 AND dados_temporarios IS NOT NULL",
    )
    .bind(paciente_id)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|(v,)| v))
}

pub async fn set_dados_temporarios(
    pool: &PgPool,
    paciente_id: Uuid,
    dados: serde_json::Value,
) -> Result<(), AppError> {
    sqlx::query(
        r#"
        INSERT INTO conversa_estado (paciente_id, dados_temporarios, atualizado_em)
        VALUES ($1, $2, NOW())
        ON CONFLICT (paciente_id)
        DO UPDATE SET dados_temporarios = EXCLUDED.dados_temporarios, atualizado_em = NOW()
        "#,
    )
    .bind(paciente_id)
    .bind(dados)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn limpar_dados_temporarios(
    pool: &PgPool,
    paciente_id: Uuid,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE conversa_estado SET dados_temporarios = NULL, atualizado_em = NOW() WHERE paciente_id = $1",
    )
    .bind(paciente_id)
    .execute(pool)
    .await?;

    Ok(())
}
