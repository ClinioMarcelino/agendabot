use crate::error::AppError;
use sqlx::PgPool;
use uuid::Uuid;

pub async fn inserir_log(
    pool: &PgPool,
    paciente_id: Uuid,
    message_id: &str,
    direcao: &str,
    conteudo: &str,
    estado_antes: Option<&str>,
    estado_depois: Option<&str>,
) -> Result<(), AppError> {
    sqlx::query(
        r#"
        INSERT INTO mensagem_log
            (paciente_id, message_id, direcao, conteudo, estado_antes, estado_depois)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(paciente_id)
    .bind(message_id)
    .bind(direcao)
    .bind(conteudo)
    .bind(estado_antes)
    .bind(estado_depois)
    .execute(pool)
    .await?;

    Ok(())
}
