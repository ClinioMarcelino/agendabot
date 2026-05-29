use crate::error::AppError;
use redis::{aio::ConnectionManager, AsyncCommands};

/// Retorna `true` se a chave é nova (não existia), `false` se já existia (mensagem duplicada).
pub async fn set_if_not_exists(
    redis: &mut ConnectionManager,
    message_id: &str,
    ttl_seconds: u64,
) -> Result<bool, AppError> {
    let key = format!("msgid:{}", message_id);
    let result: bool = redis
        .set_nx(&key, "1")
        .await?;

    if result {
        let _: () = redis.expire(&key, ttl_seconds as i64).await?;
    }

    Ok(result)
}
