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
        RETURNING id, profissional_id, numero_whatsapp, nome, cpf, criado_em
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
        "SELECT id, profissional_id, numero_whatsapp, nome, cpf, criado_em \
         FROM paciente WHERE numero_whatsapp = $1 AND profissional_id = $2",
    )
    .bind(numero)
    .bind(profissional_id)
    .fetch_optional(pool)
    .await?;

    Ok(paciente)
}

/// Atualiza nome e CPF do paciente. Se já existir outro paciente com o mesmo CPF,
/// retorna o ID do paciente existente para que o chamador possa reassociar o número.
pub async fn atualizar_nome_e_cpf(
    pool: &PgPool,
    paciente_id: Uuid,
    nome: &str,
    cpf: &str,
) -> Result<Uuid, AppError> {
    // Verifica se o CPF já existe para outro paciente no mesmo profissional
    let existente: Option<(Uuid,)> = sqlx::query_as(
        r#"
        SELECT p.id FROM paciente p
        WHERE p.cpf = $1
          AND p.profissional_id = (SELECT profissional_id FROM paciente WHERE id = $2)
          AND p.id != $2
        LIMIT 1
        "#,
    )
    .bind(cpf)
    .bind(paciente_id)
    .fetch_optional(pool)
    .await?;

    if let Some((id_existente,)) = existente {
        // Reassocia o número do whatsapp para o paciente já cadastrado com este CPF
        sqlx::query(
            "UPDATE paciente SET numero_whatsapp = (SELECT numero_whatsapp FROM paciente WHERE id = $1) \
             WHERE id = $2",
        )
        .bind(paciente_id)
        .bind(id_existente)
        .execute(pool)
        .await?;

        // Remove o registro duplicado
        sqlx::query("DELETE FROM paciente WHERE id = $1")
            .bind(paciente_id)
            .execute(pool)
            .await?;

        return Ok(id_existente);
    }

    // Nenhum conflito — apenas atualiza nome e CPF
    sqlx::query(
        "UPDATE paciente SET nome = $1, cpf = $2 WHERE id = $3",
    )
    .bind(nome)
    .bind(cpf)
    .bind(paciente_id)
    .execute(pool)
    .await?;

    Ok(paciente_id)
}

pub async fn atualizar_nome(
    pool: &PgPool,
    paciente_id: Uuid,
    nome: &str,
) -> Result<(), AppError> {
    sqlx::query("UPDATE paciente SET nome = $1 WHERE id = $2")
        .bind(nome)
        .bind(paciente_id)
        .execute(pool)
        .await?;
    Ok(())
}
