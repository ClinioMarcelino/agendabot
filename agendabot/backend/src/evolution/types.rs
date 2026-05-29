use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct WebhookPayload {
    pub event: Option<String>,
    pub instance: Option<String>,
    pub data: MessageData,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageData {
    pub key: MessageKey,
    pub message: Option<MessageContent>,
    pub message_type: Option<String>,
    pub message_timestamp: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageKey {
    pub remote_jid: String,
    pub from_me: bool,
    pub id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageContent {
    pub conversation: Option<String>,
    pub extended_text_message: Option<ExtendedTextMessage>,
}

#[derive(Debug, Deserialize)]
pub struct ExtendedTextMessage {
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct SendTextRequest {
    pub number: String,
    pub text: String,
}
