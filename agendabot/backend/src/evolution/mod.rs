mod client;
mod webhook;
pub mod types;

pub use client::EvolutionClient;
pub use types::WebhookPayload;
pub use webhook::{deve_processar, extrair_numero, extrair_texto};
