use crate::error::AppError;
use redis::{aio::ConnectionManager, AsyncCommands};

/// Tenta adquirir lock do slot. Retorna `true` se obteve, `false` se já bloqueado.
pub async fn lock_slot(
    redis: &mut ConnectionManager,
    slot_key: &str,
    ttl_seconds: u64,
) -> Result<bool, AppError> {
    let key = format!("lock:slot:{}", slot_key);
    let result: bool = redis.set_nx(&key, "1").await?;

    if result {
        let _: () = redis.expire(&key, ttl_seconds as i64).await?;
    }

    Ok(result)
}

pub async fn unlock_slot(
    redis: &mut ConnectionManager,
    slot_key: &str,
) -> Result<(), AppError> {
    let key = format!("lock:slot:{}", slot_key);
    let _: () = redis.del(&key).await?;
    Ok(())
}
