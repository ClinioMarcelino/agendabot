use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Slot {
    pub inicio: DateTime<Utc>,
    pub fim: DateTime<Utc>,
}

impl Slot {
    pub fn chave(&self) -> String {
        self.inicio.format("%Y%m%dT%H%M%SZ").to_string()
    }
}

#[derive(Debug, Serialize)]
pub struct FreeBusyRequest {
    #[serde(rename = "timeMin")]
    pub time_min: String,
    #[serde(rename = "timeMax")]
    pub time_max: String,
    #[serde(rename = "timeZone")]
    pub time_zone: String,
    pub items: Vec<CalendarItem>,
}

#[derive(Debug, Serialize)]
pub struct CalendarItem {
    pub id: String,
}

#[derive(Debug, Deserialize)]
pub struct FreeBusyResponse {
    pub calendars: std::collections::HashMap<String, CalendarBusy>,
}

#[derive(Debug, Deserialize)]
pub struct CalendarBusy {
    pub busy: Vec<BusyPeriod>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct BusyPeriod {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct EventInsertBody {
    pub summary: String,
    pub description: String,
    pub start: EventTime,
    pub end: EventTime,
}

#[derive(Debug, Serialize)]
pub struct EventTime {
    #[serde(rename = "dateTime")]
    pub date_time: String,
    #[serde(rename = "timeZone")]
    pub time_zone: String,
}

#[derive(Debug, Deserialize)]
pub struct EventInsertResponse {
    pub id: String,
}
