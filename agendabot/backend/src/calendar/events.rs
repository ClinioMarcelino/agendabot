use crate::error::AppError;
use reqwest::Client;
use super::auth::GoogleAuth;
use super::types::{EventInsertBody, EventInsertResponse, EventTime, Slot};

const CALENDAR_BASE_URL: &str = "https://www.googleapis.com/calendar/v3";

pub async fn criar_evento(
    http: &Client,
    auth: &GoogleAuth,
    slot: &Slot,
    nome_paciente: Option<&str>,
    calendar_id: &str,
    timezone: &str,
) -> Result<String, AppError> {
    let token = auth.access_token().await?;

    let summary = match nome_paciente {
        Some(nome) if !nome.is_empty() => format!("Consulta — {}", nome),
        _ => "Consulta — AgendaBot".to_string(),
    };

    let body = EventInsertBody {
        summary,
        description: "Agendado via WhatsApp pelo AgendaBot".to_string(),
        start: EventTime {
            date_time: slot.inicio.to_rfc3339(),
            time_zone: timezone.to_string(),
        },
        end: EventTime {
            date_time: slot.fim.to_rfc3339(),
            time_zone: timezone.to_string(),
        },
    };

    let url = format!(
        "{}/calendars/{}/events",
        CALENDAR_BASE_URL,
        percent_encode(calendar_id)
    );

    let response = http
        .post(&url)
        .bearer_auth(&token)
        .json(&body)
        .send()
        .await
        .map_err(AppError::External)?;

    if !response.status().is_success() {
        let status = response.status();
        let body_text = response.text().await.unwrap_or_default();
        return Err(AppError::Calendar(format!(
            "Falha ao criar evento. Status: {}. Body: {}",
            status, body_text
        )));
    }

    let event: EventInsertResponse = response.json().await.map_err(AppError::External)?;
    Ok(event.id)
}

pub async fn cancelar_evento(
    http: &Client,
    auth: &GoogleAuth,
    event_id: &str,
    calendar_id: &str,
) -> Result<(), AppError> {
    let token = auth.access_token().await?;

    let url = format!(
        "{}/calendars/{}/events/{}",
        CALENDAR_BASE_URL,
        percent_encode(calendar_id),
        event_id
    );

    let response = http
        .delete(&url)
        .bearer_auth(&token)
        .send()
        .await
        .map_err(AppError::External)?;

    let status = response.status();
    // 204 No Content = sucesso, 410 Gone = já deletado
    if !status.is_success() && status.as_u16() != 410 {
        return Err(AppError::Calendar(format!(
            "Falha ao cancelar evento. Status: {}",
            status
        )));
    }

    Ok(())
}

fn percent_encode(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' => {
                vec![c]
            }
            other => format!("%{:02X}", other as u32).chars().collect::<Vec<_>>(),
        })
        .collect()
}
