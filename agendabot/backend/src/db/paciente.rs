use crate::domain::Paciente;
use crate::error::AppError;
use sqlx::PgPool;
use uuid::Uuid;

pub async fn upsert_paciente(
    pool: &PgPool,
    numero_whatsapp: &str,
    profissional_id: Uuid,
) -> Result<Paciente, AppError> {
    let paciente = sqlx::query_as::<_, Paciente>(
        r#"
        INSERT INTO paciente (profissional_id, numero_whatsapp)
        VALUES ($1, $2)
        ON CONFLICT (profissional_id, numero_whatsapp)
        DO UPDATE SET numero_whatsapp = EXCLUDED.numero_whatsapp
        RETURNING id, profissional_id, numero_whatsapp, nome, criado_em
        "#,
    )
    .bind(profissional_id)
    .bind(numero_whatsapp)
    .fetch_one(pool)
    .await?;

    Ok(paciente)
}

pub async fn buscar_paciente_por_numero(
    pool: &PgPool,
    numero: &str,
    profissional_id: Uuid,
) -> Result<Option<Paciente>, AppError> {
    let paciente = sqlx::query_as::<_, Paciente>(
        "SELECT id, profissional_id, numero_whatsapp, nome, criado_em \
         FROM paciente WHERE numero_whatsapp = $1 AND profissional_id = $2",
    )
    .bind(numero)
    .bind(profissional_id)
    .fetch_optional(pool)
    .await?;

    Ok(paciente)
}
