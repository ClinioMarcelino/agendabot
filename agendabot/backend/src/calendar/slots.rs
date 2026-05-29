use crate::config::Config;
use crate::error::AppError;
use chrono::{DateTime, Datelike, Duration, NaiveTime, TimeZone, Utc, Weekday};
use chrono_tz::Tz;
use super::types::{BusyPeriod, Slot};

pub fn calcular_slots_livres(
    config: &Config,
    periodos_ocupados: &[BusyPeriod],
    agora: DateTime<Utc>,
    dias: i64,
) -> Result<Vec<Slot>, AppError> {
    let tz: Tz = config
        .agenda_timezone
        .parse()
        .map_err(|_| AppError::Config(format!("Timezone inválida: {}", config.agenda_timezone)))?;

    let slot_duracao = Duration::minutes(config.agenda_slot_duration_minutes);
    let mut slots_livres = Vec::new();

    let agora_local = agora.with_timezone(&tz);
    let fim_janela_naive = (agora + Duration::days(dias))
        .with_timezone(&tz)
        .date_naive();

    let mut data_atual = agora_local.date_naive();

    while data_atual <= fim_janela_naive {
        let dia_semana = data_atual.weekday();

        if let Some((inicio_time, fim_time)) = horario_para_dia(dia_semana) {
            let slot_inicio_naive = data_atual.and_time(inicio_time);
            let slot_fim_dia_naive = data_atual.and_time(fim_time);

            if let Some(slot_inicio_local) = tz.from_local_datetime(&slot_inicio_naive).single() {
                let mut slot_inicio_utc = slot_inicio_local.with_timezone(&Utc);
                let slot_fim_dia_utc = tz
                    .from_local_datetime(&slot_fim_dia_naive)
                    .single()
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|| slot_inicio_utc + Duration::hours(10));

                while slot_inicio_utc + slot_duracao <= slot_fim_dia_utc {
                    let slot_fim_utc = slot_inicio_utc + slot_duracao;

                    if slot_inicio_utc <= agora {
                        slot_inicio_utc = slot_fim_utc;
                        continue;
                    }

                    let livre = !periodos_ocupados.iter().any(|ocupado| {
                        slot_inicio_utc < ocupado.end && slot_fim_utc > ocupado.start
                    });

                    if livre {
                        slots_livres.push(Slot {
                            inicio: slot_inicio_utc,
                            fim: slot_fim_utc,
                        });
                    }

                    slot_inicio_utc = slot_fim_utc;
                }
            }
        }

        data_atual = data_atual
            .succ_opt()
            .unwrap_or_else(|| data_atual + chrono::Days::new(1));
    }

    Ok(slots_livres)
}

fn horario_para_dia(dia: Weekday) -> Option<(NaiveTime, NaiveTime)> {
    match dia {
        Weekday::Sat | Weekday::Sun => None,
        _ => Some((
            NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
            NaiveTime::from_hms_opt(18, 0, 0).unwrap(),
        )),
    }
}
