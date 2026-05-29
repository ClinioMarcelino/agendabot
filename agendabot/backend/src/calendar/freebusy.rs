use crate::error::AppError;
use chrono::{DateTime, Utc};
use reqwest::Client;
use super::auth::GoogleAuth;
use super::types::{BusyPeriod, CalendarItem, FreeBusyRequest, FreeBusyResponse};

const CALENDAR_BASE_URL: &str = "https://www.googleapis.com/calendar/v3";

pub async fn consultar_freebusy(
    http: &Client,
    auth: &GoogleAuth,
    calendar_id: &str,
    inicio: DateTime<Utc>,
    fim: DateTime<Utc>,
    timezone: &str,
) -> Result<Vec<BusyPeriod>, AppError> {
    let token = auth.access_token().await?;

    let body = FreeBusyRequest {
        time_min: inicio.to_rfc3339(),
        time_max: fim.to_rfc3339(),
        time_zone: timezone.to_string(),
        items: vec![CalendarItem {
            id: calendar_id.to_string(),
        }],
    };

    let response = http
        .post(format!("{}/freeBusy", CALENDAR_BASE_URL))
        .bearer_auth(&token)
        .json(&body)
        .send()
        .await
        .map_err(AppError::External)?;

    if !response.status().is_success() {
        let status = response.status();
        let body_text = response.text().await.unwrap_or_default();
        return Err(AppError::Calendar(format!(
            "FreeBusy falhou. Status: {}. Body: {}",
            status, body_text
        )));
    }

    let freebusy: FreeBusyResponse = response.json().await.map_err(AppError::External)?;

    let periodos = freebusy
        .calendars
        .get(calendar_id)
        .map(|c| c.busy.clone())
        .unwrap_or_default();

    Ok(periodos)
}
