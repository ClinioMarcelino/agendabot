/// Simulador de conversa via CLI — testa a FSM do AgendaBot sem chip WhatsApp.
///
/// Requer PostgreSQL e Redis rodando (via docker-compose).
/// O Google Calendar é substituído por um mock que retorna slots fictícios.
///
/// Uso:
///   cargo run --bin simulador
///   NUMERO=5521999990000 cargo run --bin simulador

use agendabot::AppState;
use async_trait::async_trait;
use chrono::{Duration, Utc};
use std::io::{self, BufRead, Write};
use std::sync::Arc;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};
use uuid::Uuid;

struct MockCalendar;

#[async_trait]
impl agendabot::calendar::CalendarService for MockCalendar {
    async fn calcular_slots_livres(
        &self,
        config: &agendabot::config::Config,
        _calendar_id: &str,
        _dias: i64,
    ) -> Result<Vec<agendabot::calendar::Slot>, agendabot::error::AppError> {
        let tz: chrono_tz::Tz = config
            .agenda_timezone
            .parse()
            .unwrap_or(chrono_tz::America::Sao_Paulo);

        let agora = Utc::now();
        let amanha = agora.with_timezone(&tz).date_naive() + chrono::naive::Days::new(1);

        let slots: Vec<agendabot::calendar::Slot> = (0..5)
            .map(|i| {
                let dia = amanha + chrono::naive::Days::new(i);
                let hora_local = dia.and_hms_opt(9 + i as u32, 0, 0).unwrap();
                let inicio = hora_local
                    .and_local_timezone(tz)
                    .single()
                    .unwrap()
                    .with_timezone(&Utc);
                let fim = inicio + Duration::minutes(config.agenda_slot_duration_minutes);
                agendabot::calendar::Slot { inicio, fim }
            })
            .collect();

        Ok(slots)
    }

    async fn verificar_slot_livre(
        &self,
        _slot: &agendabot::calendar::Slot,
        _calendar_id: &str,
        _timezone: &str,
    ) -> Result<bool, agendabot::error::AppError> {
        Ok(true)
    }

    async fn criar_evento(
        &self,
        slot: &agendabot::calendar::Slot,
        nome_paciente: Option<&str>,
        _calendar_id: &str,
        _timezone: &str,
    ) -> Result<String, agendabot::error::AppError> {
        let event_id = format!(
            "mock_{}_{}",
            nome_paciente.unwrap_or("paciente").replace(' ', "_"),
            slot.inicio.timestamp()
        );
        println!("\n  [CALENDAR] Evento criado: {}", event_id);
        Ok(event_id)
    }

    async fn cancelar_evento(
        &self,
        event_id: &str,
        _calendar_id: &str,
    ) -> Result<(), agendabot::error::AppError> {
        println!("\n  [CALENDAR] Evento cancelado: {}", event_id);
        Ok(())
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenv::dotenv().ok();

    tracing_subscriber::registry()
        .with(EnvFilter::new("warn"))
        .with(tracing_subscriber::fmt::layer().with_target(false))
        .init();

    let cfg = agendabot::config::Config::from_env()?;
    let cfg = Arc::new(cfg);

    let db = sqlx::postgres::PgPoolOptions::new()
        .max_connections(5)
        .connect(&cfg.database_url)
        .await
        .map_err(|e| {
            anyhow::anyhow!(
                "Falha ao conectar ao PostgreSQL: {e}\n  Certifique-se de que o docker-compose está rodando."
            )
        })?;

    sqlx::migrate!("./migrations").run(&db).await?;

    let redis_client = redis::Client::open(cfg.redis_url.clone())?;
    let redis_conn = redis::aio::ConnectionManager::new(redis_client)
        .await
        .map_err(|e| {
            anyhow::anyhow!(
                "Falha ao conectar ao Redis: {e}\n  Certifique-se de que o docker-compose está rodando."
            )
        })?;

    // Evolution client fictício — não é chamado pelo simulador
    let evolution = Arc::new(agendabot::evolution::EvolutionClient::new(
        "http://localhost:8080".to_string(),
        "mock-api-key".to_string(),
        "simulador".to_string(),
    ));

    let state = AppState {
        db: db.clone(),
        redis: redis_conn,
        evolution,
        calendar: Arc::new(MockCalendar),
        config: cfg.clone(),
    };

    let numero = std::env::var("NUMERO").unwrap_or_else(|_| "5500000000000".to_string());

    seed_profissional(&db, cfg.profissional_id).await?;

    let paciente = agendabot::db::upsert_paciente(&db, &numero, cfg.profissional_id).await?;

    let mut estado_atual = agendabot::db::get_estado_conversa(&db, paciente.id).await?;

    let separador = "─".repeat(60);
    println!("\n{}", separador);
    println!("  AgendaBot — Simulador CLI");
    println!("  Número: {}  |  ID: {}", numero, paciente.id);
    println!("  Estado inicial: {}", estado_atual.as_str());
    println!("{}", separador);
    println!("  Comandos: /reset  /estado  /sair");
    println!("{}\n", separador);

    let stdin = io::stdin();
    let mut linhas = stdin.lock().lines();

    loop {
        print!("Você> ");
        io::stdout().flush()?;

        let linha = match linhas.next() {
            Some(Ok(l)) => l,
            _ => break,
        };
        let texto = linha.trim().to_string();

        if texto.is_empty() {
            continue;
        }

        match texto.as_str() {
            "/sair" | "/exit" | "/quit" => {
                println!("Simulador encerrado.");
                break;
            }
            "/estado" => {
                println!("  [SIM] Estado: {}", estado_atual.as_str());
                if let Ok(Some(d)) =
                    agendabot::db::get_dados_temporarios(&db, paciente.id).await
                {
                    println!("  [SIM] Dados temporários: {}", d);
                }
                continue;
            }
            "/reset" => {
                agendabot::db::set_estado_conversa(
                    &db,
                    paciente.id,
                    &agendabot::domain::EstadoConversa::Inicio,
                )
                .await?;
                agendabot::db::limpar_dados_temporarios(&db, paciente.id).await?;
                estado_atual = agendabot::domain::EstadoConversa::Inicio;
                println!("  [SIM] Conversa resetada → INICIO");
                continue;
            }
            _ => {}
        }

        let estado_antes = estado_atual.as_str().to_string();

        match agendabot::fsm::processar(estado_atual.clone(), &texto, &paciente, &state).await {
            Ok((novo_estado, resposta)) => {
                agendabot::db::set_estado_conversa(&db, paciente.id, &novo_estado).await?;

                println!("\nBot> {}\n", resposta.replace('\n', "\n     "));
                println!(
                    "  [SIM] {} → {}\n",
                    estado_antes,
                    novo_estado.as_str()
                );

                estado_atual = novo_estado;
            }
            Err(e) => {
                eprintln!("  [ERRO] {}", e);
            }
        }
    }

    Ok(())
}

async fn seed_profissional(pool: &sqlx::PgPool, profissional_id: Uuid) -> anyhow::Result<()> {
    sqlx::query(
        r#"
        INSERT INTO profissional (id, nome, evolution_instance, google_calendar_id)
        VALUES ($1, 'Consultório Demo', 'simulador', 'mock@calendar.com')
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .bind(profissional_id)
    .execute(pool)
    .await?;
    Ok(())
}
