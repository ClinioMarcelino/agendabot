mod worker;

use crate::AppState;
use tokio::time::{interval, Duration};
use tracing::info;

pub async fn iniciar_worker(state: AppState) {
    info!("Worker de lembretes iniciado (ciclo: 15 minutos)");
    let mut ticker = interval(Duration::from_secs(15 * 60));

    loop {
        ticker.tick().await;
        info!("Worker de lembretes: executando ciclo");
        worker::executar_ciclo(&state).await;
    }
}
