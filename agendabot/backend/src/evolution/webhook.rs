use super::types::WebhookPayload;

/// Extrai o número do remetente do remoteJid.
/// "5521999999999@s.whatsapp.net" → "5521999999999"
pub fn extrair_numero(remote_jid: &str) -> String {
    remote_jid
        .split('@')
        .next()
        .unwrap_or(remote_jid)
        .to_string()
}

/// Extrai o texto da mensagem, suportando conversation e extendedTextMessage.
pub fn extrair_texto(payload: &WebhookPayload) -> Option<String> {
    payload.data.message.as_ref().and_then(|msg| {
        msg.conversation
            .clone()
            .or_else(|| msg.extended_text_message.as_ref().map(|e| e.text.clone()))
    })
}

/// Verifica se a mensagem deve ser processada (não é fromMe, é texto).
pub fn deve_processar(payload: &WebhookPayload) -> bool {
    if payload.data.key.from_me {
        return false;
    }
    let message_type = payload.data.message_type.as_deref().unwrap_or("");
    matches!(message_type, "conversation" | "extendedTextMessage")
}
