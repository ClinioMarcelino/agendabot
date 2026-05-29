# Plano de Desenvolvimento de Software
## AgendaBot — Agendamento via WhatsApp para Profissionais de Saúde

**Autor:** Clínio
**Versão:** 1.0
**Status:** Planejamento — nenhum código deve ser escrito antes deste documento estar aprovado

---

## Índice

1. Visão geral e escopo
2. Arquitetura do sistema
3. Casos de uso
4. Diagramas de sequência
5. Infraestrutura
6. Estrutura de diretórios e responsabilidade dos arquivos
7. Modelo de dados (PostgreSQL)
8. Pseudocódigo com lógicas explícitas
9. Integrações externas
10. Tratamento de erros e idempotência
11. Observabilidade
12. Decisões técnicas registradas

---

## 1. Visão geral e escopo

### O que é

AgendaBot é um sistema SaaS que permite ao paciente agendar, confirmar e cancelar consultas conversando via WhatsApp. O backend em Rust orquestra três serviços externos: a Evolution API (gateway WhatsApp), a Google Calendar API (fonte da verdade da agenda) e o PostgreSQL (estado das conversas, pacientes e logs).

### O que está no escopo do MVP

- Receber mensagens de pacientes via WhatsApp
- Conduzir o paciente por um fluxo conversacional até confirmar um agendamento
- Consultar disponibilidade no Google Calendar do profissional
- Criar, cancelar e consultar eventos no Google Calendar
- Enviar lembretes automáticos antes da consulta
- Tratar resposta do paciente ao lembrete (confirmar ou cancelar)
- Garantir que marcações manuais do profissional nunca sejam sobrepostas pelo bot

### O que está fora do escopo do MVP

- Pagamento ou sinal financeiro
- Múltiplos profissionais por conta
- Integração com prontuário ou faturamento
- App nativo (mobile ou desktop)
- Painel web de agenda (o profissional usa o Google Calendar)

### Stack decidida

| Camada | Tecnologia | Justificativa |
|---|---|---|
| Gateway WhatsApp | Evolution API (Docker, modo Baileys no MVP) | Open-source, auto-hospedado, suporta migração para Cloud API sem reescrita |
| Backend | Rust + axum | Performance, segurança de tipos, async nativo (Tokio) |
| Agenda | Google Calendar API (Service Account) | Fonte da verdade já usada pelo profissional; freebusy resolve disponibilidade |
| Banco | PostgreSQL | Estado das conversas, pacientes, logs, mapa evento↔agendamento |
| Cache | Redis | Idempotência de webhooks, lock de slot, estado de conversa rápido |
| Lembretes | Worker Rust (tokio task agendada) | Sem dependência externa adicional |

---

## 2. Arquitetura do sistema

### 2.1 Visão macro

```
┌─────────────────────────────────────────────────────────────────┐
│  Paciente (WhatsApp)                                            │
└────────────────────────────┬────────────────────────────────────┘
                             │ mensagem
                             ▼
┌─────────────────────────────────────────────────────────────────┐
│  Evolution API  (Docker)                                        │
│  ├─ mantém sessão WhatsApp (Baileys / Cloud API)                │
│  ├─ dispara webhook MESSAGES_UPSERT ao receber mensagem         │
│  └─ expõe endpoint de envio: POST /message/sendText/{instance}  │
└────────────────────────────┬────────────────────────────────────┘
                             │ HTTP POST webhook
                             ▼
┌─────────────────────────────────────────────────────────────────┐
│  Backend Rust (axum + tokio)                                    │
│                                                                 │
│  ┌──────────────┐  ┌──────────────────┐  ┌──────────────────┐  │
│  │ HTTP Server  │  │ Máquina de       │  │ Worker de        │  │
│  │ (axum)       │  │ Estados          │  │ Lembretes        │  │
│  │              │  │ (fluxo conversa) │  │ (tokio task)     │  │
│  └──────┬───────┘  └────────┬─────────┘  └────────┬─────────┘  │
│         │                  │                      │            │
│         └──────────────────┴──────────────────────┘            │
│                            │                                   │
│         ┌──────────────────┼──────────────────┐                │
│         ▼                  ▼                  ▼                │
│  ┌─────────────┐  ┌──────────────┐  ┌──────────────┐          │
│  │ Evolution   │  │ Google       │  │ PostgreSQL   │          │
│  │ Client      │  │ Calendar     │  │ + Redis      │          │
│  │ (reqwest)   │  │ Client       │  │              │          │
│  └─────────────┘  └──────────────┘  └──────────────┘          │
└─────────────────────────────────────────────────────────────────┘
         │                  │                  │
         ▼                  ▼                  ▼
  Evolution API      Google Calendar      PostgreSQL
  (envio de msg)     API (REST)           + Redis
```

### 2.2 Princípios arquiteturais

**Separação de responsabilidades.** Cada módulo tem uma única razão para mudar. O webhook handler não sabe sobre Google Calendar; o cliente do Google Calendar não sabe sobre WhatsApp.

**Fail-fast no webhook.** O endpoint de webhook responde HTTP 200 imediatamente e despacha o processamento para uma Tokio task em background. A Evolution API não fica bloqueada esperando.

**Idempotência por messageId.** Webhooks duplicados (reenvio da Evolution) são descartados antes de qualquer processamento, usando Redis como barreira.

**Google Calendar como árbitro da agenda.** O sistema nunca mantém uma cópia local dos horários ocupados. A única fonte da verdade é o `freeBusy` do Google. Isso elimina conflitos de sincronização e garante a regra "manual sobrepõe API" sem lógica adicional.

**Máquina de estados determinística.** O fluxo conversacional é um conjunto finito de estados e transições. Cada mensagem do paciente é um input; a transição de estado e a resposta são outputs determinísticos. Não há LLM na v1 — apenas correspondência de intenção por palavras-chave e regex.

### 2.3 Módulos do backend Rust

```
backend/
  ├── http/          — servidor axum, rotas, handlers de webhook
  ├── fsm/           — máquina de estados da conversa
  ├── calendar/      — cliente Google Calendar API
  ├── evolution/     — cliente Evolution API (envio de mensagens)
  ├── reminder/      — worker de lembretes
  ├── db/            — queries PostgreSQL via sqlx
  ├── cache/         — Redis (idempotência, lock de slot)
  ├── config/        — carregamento de configuração do ambiente
  ├── domain/        — tipos de domínio (Paciente, Agendamento, Estado, ...)
  └── error/         — tipos de erro centralizados e conversões
```

---

## 3. Casos de uso

### UC-01 — Paciente inicia conversa e agenda consulta

**Ator:** Paciente
**Pré-condição:** Profissional tem instância Evolution ativa e calendário compartilhado com a Service Account.
**Fluxo principal:**

1. Paciente envia qualquer mensagem para o número WhatsApp do consultório.
2. Sistema identifica o número do paciente e verifica se já tem cadastro; se não, cria.
3. Sistema verifica o estado atual da conversa; se não existe, inicia no estado `INICIO`.
4. Sistema responde com mensagem de boas-vindas e menu principal.
5. Paciente escolhe "Agendar consulta".
6. Sistema consulta o Google Calendar (`freeBusy`) e calcula os slots livres nos próximos N dias.
7. Sistema exibe até 5 opções de horário para o paciente escolher.
8. Paciente escolhe um horário (digita o número da opção).
9. Sistema exibe resumo: data, hora, profissional. Pede confirmação.
10. Paciente confirma.
11. Sistema cria o evento no Google Calendar (`events.insert`).
12. Sistema salva o agendamento no PostgreSQL com o `eventId` retornado.
13. Sistema envia mensagem de confirmação ao paciente com data e hora.
14. Estado da conversa vai para `AGENDADO`.

**Fluxos alternativos:**
- 5a. Paciente escolhe "Cancelar consulta" → vai para UC-03.
- 6a. Não há horários disponíveis nos próximos N dias → sistema informa e oferece contato com atendente.
- 8a. Paciente digita opção inválida → sistema repete as opções com mensagem de erro.
- 9a. Paciente cancela a confirmação → sistema volta ao menu principal.
- 11a. Google Calendar retorna erro de conflito (corrida de horário) → sistema avisa paciente, recalcula disponibilidade e oferece novas opções.

---

### UC-02 — Paciente recebe lembrete e confirma

**Ator:** Sistema (automático) + Paciente
**Trigger:** Worker de lembretes detecta consulta nas próximas 24h sem confirmação.
**Fluxo principal:**

1. Worker lê agendamentos com consulta entre agora e 24h a partir de agora, com status `PENDENTE`.
2. Para cada agendamento, sistema envia mensagem de lembrete ao paciente via Evolution.
3. Sistema atualiza o agendamento para status `LEMBRETE_ENVIADO`.
4. Paciente responde "1" (confirmar) ou "2" (cancelar).
5. Sistema recebe a resposta via webhook normalmente.
6. Máquina de estados, no estado `AGUARDANDO_CONFIRMACAO_LEMBRETE`, processa:
   - "1" → atualiza agendamento para `CONFIRMADO`, responde confirmação.
   - "2" → chama `events.delete` no Google Calendar, atualiza para `CANCELADO`, responde com mensagem de cancelamento.

**Fluxos alternativos:**
- 4a. Paciente não responde → sistema reenvia lembrete 2h antes (se configurado).
- 4b. Paciente responde algo inesperado → sistema repete a pergunta de confirmação.

---

### UC-03 — Paciente cancela consulta por iniciativa própria

**Ator:** Paciente
**Fluxo principal:**

1. Paciente envia mensagem com intenção de cancelar ("cancelar", "não vou poder ir", etc.).
2. Sistema identifica intenção de cancelamento e verifica se há agendamento futuro.
3. Sistema exibe o agendamento encontrado e pede confirmação do cancelamento.
4. Paciente confirma.
5. Sistema chama `events.delete` no Google Calendar.
6. Sistema atualiza agendamento para `CANCELADO` no PostgreSQL.
7. Sistema confirma o cancelamento ao paciente.

**Fluxos alternativos:**
- 2a. Não há agendamento futuro → sistema informa e volta ao menu.
- 4a. Paciente não confirma → sistema volta ao menu sem cancelar.

---

### UC-04 — Profissional bloqueia um horário

**Ator:** Profissional (sem interação com o sistema AgendaBot)
**Fluxo:**

1. Profissional cria um evento qualquer no Google Calendar dele (no app do Google).
2. Na próxima consulta de disponibilidade do bot, o `freeBusy` retorna aquele horário como ocupado.
3. O bot não oferece aquele horário a nenhum paciente.

**Nota:** Este caso de uso não requer nenhum desenvolvimento. É o comportamento natural da integração com o Google Calendar.

---

### UC-05 — Paciente quer falar com atendente humano

**Ator:** Paciente
**Fluxo:**

1. Paciente envia "atendente", "humano", "falar com alguém" ou similar em qualquer estado.
2. Sistema reconhece a intenção de escalonamento.
3. Sistema envia mensagem informando que um atendente entrará em contato e encerra o fluxo do bot.
4. Sistema registra o pedido no log para notificação do profissional (por enquanto, apenas no log — notificação ativa é pós-MVP).

---

## 4. Diagramas de sequência

### SEQ-01 — Agendamento completo (caminho feliz)

```
Paciente        WhatsApp     Evolution API    Backend Rust    Redis    PostgreSQL    Google Calendar
   │               │               │               │            │          │               │
   │──"oi"────────►│               │               │            │          │               │
   │               │──MESSAGES─────►│               │            │          │               │
   │               │   UPSERT      │──POST /webhook►│            │          │               │
   │               │               │               │──check msg─►│          │               │
   │               │               │               │  idempotência          │               │
   │               │               │               │◄─ok (novo)─│          │               │
   │               │               │               │──GET estado─────────►  │               │
   │               │               │               │◄─estado INICIO──────── │               │
   │               │               │◄─POST sendText─│            │          │               │
   │               │◄──"Olá! Menu"─│               │            │          │               │
   │◄──"Olá! Menu"─│               │               │            │          │               │
   │               │               │               │──salva estado MENU────►│               │
   │               │               │               │            │          │               │
   │──"1"(agendar)►│               │               │            │          │               │
   │               │──MESSAGES─────►│               │            │          │               │
   │               │   UPSERT      │──POST /webhook►│            │          │               │
   │               │               │               │──check──────►│          │               │
   │               │               │               │◄─ok─────────│          │               │
   │               │               │               │──GET estado─────────►  │               │
   │               │               │               │◄─estado MENU────────── │               │
   │               │               │               │──POST freeBusy──────────────────────►  │
   │               │               │               │◄─busy slots─────────────────────────── │
   │               │               │               │  (calcula livres)      │               │
   │               │               │◄─POST sendText─│            │          │               │
   │◄──"Horários:"─│               │               │            │          │               │
   │               │               │               │──salva estado ESCOLHENDO_HORARIO──────►│
   │               │               │               │            │          │               │
   │──"2"(horário)►│               │               │            │          │               │
   │               │──MESSAGES─────►│               │            │          │               │
   │               │   UPSERT      │──POST /webhook►│            │          │               │
   │               │               │               │  (processa, exibe resumo)              │
   │               │               │◄─POST sendText─│            │          │               │
   │◄──"Confirmar?"│               │               │            │          │               │
   │               │               │               │──salva estado CONFIRMANDO─────────────►│
   │               │               │               │            │          │               │
   │──"sim"────────►│               │               │            │          │               │
   │               │──MESSAGES─────►│               │            │          │               │
   │               │   UPSERT      │──POST /webhook►│            │          │               │
   │               │               │               │──LOCK slot──►│         │               │
   │               │               │               │──POST freeBusy (verificação final)────►│
   │               │               │               │◄─livre──────────────────────────────── │
   │               │               │               │──POST events.insert────────────────────►
   │               │               │               │◄─eventId───────────────────────────── │
   │               │               │               │──INSERT agendamento──────────────────► │
   │               │               │               │──UNLOCK slot─►│        │               │
   │               │               │◄─POST sendText─│            │          │               │
   │◄──"Confirmado"│               │               │            │          │               │
   │               │               │               │──salva estado AGENDADO────────────────►│
```

---

### SEQ-02 — Worker de lembretes

```
Worker Rust     PostgreSQL    Google Calendar    Evolution API    Paciente
    │               │               │                 │              │
    │ (a cada 15min)│               │                 │              │
    │──SELECT agendamentos próximas 24h, status=PENDENTE──────────► │
    │◄──lista de agendamentos──────────────────────────────────────  │
    │               │               │                 │              │
    │  para cada agendamento:       │                 │              │
    │──POST sendText (lembrete)───────────────────────►│              │
    │               │               │                 │──mensagem────►│
    │──UPDATE status=LEMBRETE_ENVIADO────────────────► │              │
    │               │               │                 │              │
    │  (paciente responde — fluxo normal via webhook)  │              │
```

---

### SEQ-03 — Webhook duplicado (idempotência)

```
Evolution API    Backend Rust    Redis
    │                │              │
    │─POST /webhook──►│              │
    │                │──SETNX messageId (TTL 24h)──►│
    │                │◄─1 (novo, processa)──────────│
    │                │  ... processamento normal ... │
    │◄─HTTP 200──────│              │
    │                │              │
    │─POST /webhook──►│  (duplicado) │
    │  (reenvio)     │──SETNX messageId──────────────►│
    │                │◄─0 (já existe, descarta)────── │
    │◄─HTTP 200──────│              │
```

---

### SEQ-04 — Corrida pelo mesmo horário (dois pacientes simultâneos)

```
Paciente A    Backend Rust    Redis    Google Calendar    Paciente B
    │               │            │            │               │
    │─"sim"─────────►│            │            │               │
    │               │─SETNX lock:slot:20250610T090000S──►│    │
    │               │◄─1 (lock obtido)────────│            │  │
    │               │            │            │               │─"sim"──►│(backend)
    │               │            │            │               │         │─SETNX lock──►│
    │               │            │            │               │         │◄─0 (bloqueado)│
    │─POST freeBusy─────────────────────────►│            │            │
    │◄─livre─────────────────────────────── │            │            │
    │─POST events.insert──────────────────►│             │            │
    │◄─eventId───────────────────────────── │             │            │
    │─DEL lock:slot────────────►│            │             │            │
    │◄─"Consulta confirmada!"   │            │             │            │
    │               │           │            │             │──"Horário ocupado, escolha outro"──►│
```

---

## 5. Infraestrutura

### 5.1 Ambiente de desenvolvimento (local)

```
docker-compose.yml
  ├── evolution-api       — porta 8080
  ├── postgres            — porta 5432
  ├── redis               — porta 6379
  └── backend-rust        — porta 3000 (cargo watch, hot-reload)
```

O backend Rust roda localmente com `cargo watch`. Para receber webhooks da Evolution local, usa-se `ngrok` ou `cloudflared tunnel` para expor a porta 3000.

### 5.2 Ambiente de produção (MVP)

```
VPS única (Ubuntu 22.04) — recomendado: 2 vCPU, 4 GB RAM, 40 GB SSD
  ├── Docker Compose
  │     ├── evolution-api       — porta interna 8080
  │     ├── postgres            — porta interna 5432 (sem exposição externa)
  │     ├── redis               — porta interna 6379 (sem exposição externa)
  │     └── backend-rust        — porta interna 3000
  │
  └── nginx (reverse proxy)
        ├── :443 → backend-rust:3000  (TLS via Let's Encrypt / certbot)
        └── :443/evolution → evolution-api:8080 (se necessário acesso externo)
```

A Evolution API e o PostgreSQL **não ficam expostos** na internet. Apenas o nginx recebe conexões externas.

### 5.3 Variáveis de ambiente

```
# Evolution API
EVOLUTION_BASE_URL=http://evolution-api:8080
EVOLUTION_API_KEY=<chave gerada na Evolution>
EVOLUTION_INSTANCE=consultorio-01

# Google Calendar
GOOGLE_SERVICE_ACCOUNT_KEY_PATH=/secrets/google-sa.json
GOOGLE_CALENDAR_ID=<id do calendário compartilhado>

# PostgreSQL
DATABASE_URL=postgres://agendabot:<senha>@postgres:5432/agendabot

# Redis
REDIS_URL=redis://redis:6379

# Backend
WEBHOOK_SECRET=<segredo para validar requisições da Evolution>
SERVER_PORT=3000
RUST_LOG=info

# Agenda do profissional
AGENDA_TIMEZONE=America/Sao_Paulo
AGENDA_SLOT_DURATION_MINUTES=30
REMINDER_HOURS_BEFORE=24
```

### 5.4 Segredos

O arquivo `google-sa.json` (Service Account key) nunca entra no repositório Git. É montado como volume Docker em produção a partir de um arquivo seguro no servidor, ou injetado via secret manager.

```
.gitignore deve conter:
  *.env
  .env*
  secrets/
  google-sa.json
```

---

## 6. Estrutura de diretórios e responsabilidade dos arquivos

```
agendabot/
│
├── docker-compose.yml          — Orquestração local: evolution, postgres, redis, backend
├── docker-compose.prod.yml     — Overrides de produção (sem volumes de dev, com restart policies)
├── nginx.conf                  — Reverse proxy, TLS termination
├── .env.example                — Template de variáveis de ambiente (sem valores reais)
├── .gitignore
│
├── backend/                    — Crate raiz do backend Rust
│   ├── Cargo.toml              — Dependências: axum, tokio, sqlx, reqwest, serde, redis, chrono
│   ├── Cargo.lock
│   │
│   ├── src/
│   │   ├── main.rs             — Ponto de entrada: carrega config, inicializa pool DB, Redis,
│   │   │                         constrói o AppState, sobe o servidor axum e o worker de lembretes
│   │   │
│   │   ├── config.rs           — Lê variáveis de ambiente, valida e constrói struct Config
│   │   │
│   │   ├── error.rs            — Enum AppError com variantes por origem (DB, Calendar, Evolution,
│   │   │                         Fsm, External). Implementa IntoResponse para axum.
│   │   │
│   │   ├── domain/
│   │   │   ├── mod.rs
│   │   │   ├── paciente.rs     — Struct Paciente { id, numero_whatsapp, nome, criado_em }
│   │   │   ├── agendamento.rs  — Struct Agendamento { id, paciente_id, event_id_google,
│   │   │   │                     status (enum), criado_em, consulta_em }
│   │   │   │                     Enum AgendamentoStatus { Pendente, LembreteEnviado,
│   │   │   │                     Confirmado, Cancelado }
│   │   │   └── conversa.rs     — Struct ConversaEstado { paciente_id, estado (enum),
│   │   │                         dados_temporarios (JSON), atualizado_em }
│   │   │                         Enum EstadoConversa { Inicio, Menu, EscolhendoHorario,
│   │   │                         Confirmando, Agendado, AguardandoConfirmacaoLembrete,
│   │   │                         AguardandoCancelamento, Escalonado }
│   │   │
│   │   ├── http/
│   │   │   ├── mod.rs          — Monta o Router axum com todas as rotas
│   │   │   ├── routes.rs       — Define as rotas: POST /webhook, GET /health
│   │   │   └── handlers/
│   │   │       ├── mod.rs
│   │   │       ├── webhook.rs  — Handler do POST /webhook:
│   │   │       │                 1. Valida o payload (fromMe, tipo texto)
│   │   │       │                 2. Checa idempotência no Redis
│   │   │       │                 3. Responde HTTP 200 imediatamente
│   │   │       │                 4. Dispara tokio::spawn com a lógica de processamento
│   │   │       └── health.rs   — GET /health → retorna { status: "ok" }
│   │   │
│   │   ├── fsm/
│   │   │   ├── mod.rs          — Função pública: processar(estado, mensagem, contexto) → (novo_estado, resposta)
│   │   │   ├── states.rs       — Implementação de cada transição de estado
│   │   │   ├── intent.rs       — Classificação de intenção por palavras-chave e regex
│   │   │   │                     Enum Intencao { Agendar, Cancelar, Confirmar, Negar,
│   │   │   │                     EscolherOpcao(u8), Atendente, Desconhecida }
│   │   │   └── templates.rs    — Strings de todas as mensagens do bot (sem lógica)
│   │   │
│   │   ├── calendar/
│   │   │   ├── mod.rs          — Struct CalendarClient e métodos públicos
│   │   │   ├── auth.rs         — Autenticação via Service Account (yup-oauth2):
│   │   │   │                     carrega JSON, obtém token, renova automaticamente
│   │   │   ├── freebusy.rs     — POST /calendar/v3/freeBusy → retorna Vec<Intervalo>
│   │   │   ├── slots.rs        — Calcula slots livres: cruza freeBusy com horário
│   │   │   │                     de funcionamento e duração da consulta
│   │   │   ├── events.rs       — events.insert (criar), events.delete (cancelar),
│   │   │   │                     events.list (próximos eventos para lembrete)
│   │   │   └── types.rs        — Structs de request/response da Google Calendar API
│   │   │
│   │   ├── evolution/
│   │   │   ├── mod.rs          — Struct EvolutionClient e métodos públicos
│   │   │   ├── client.rs       — POST /message/sendText/{instance} via reqwest
│   │   │   ├── webhook.rs      — Struct do payload de entrada MESSAGES_UPSERT
│   │   │   │                     (deserialização do JSON da Evolution)
│   │   │   └── types.rs        — Structs auxiliares (MessageKey, MessageData, etc.)
│   │   │
│   │   ├── reminder/
│   │   │   ├── mod.rs          — Função pública: iniciar_worker(state) → JoinHandle
│   │   │   └── worker.rs       — Loop com intervalo de 15 min:
│   │   │                         busca agendamentos próximos → envia lembrete →
│   │   │                         atualiza status no PostgreSQL
│   │   │
│   │   ├── db/
│   │   │   ├── mod.rs          — Inicialização do PgPool (sqlx)
│   │   │   ├── paciente.rs     — upsert_paciente, buscar_por_numero
│   │   │   ├── agendamento.rs  — inserir, atualizar_status, buscar_proximos,
│   │   │   │                     buscar_por_paciente, buscar_por_event_id
│   │   │   └── conversa.rs     — get_estado, set_estado, limpar_dados_temporarios
│   │   │
│   │   └── cache/
│   │       ├── mod.rs          — Inicialização da conexão Redis
│   │       ├── idempotencia.rs — set_if_not_exists(message_id, TTL) → bool
│   │       └── lock.rs         — lock_slot(slot_key, TTL) → bool, unlock_slot(slot_key)
│   │
│   └── migrations/             — Migrações SQL (sqlx-cli)
│       ├── 001_create_profissional.sql
│       ├── 002_create_agenda_config.sql
│       ├── 003_create_paciente.sql
│       ├── 004_create_agendamento.sql
│       ├── 005_create_conversa_estado.sql
│       └── 006_create_mensagem_log.sql
│
└── docs/                       — Este documento e os demais
    ├── plano-negocio.md
    ├── plano-tecnico.md
    └── plano-software.md       ← este arquivo
```

---

## 7. Modelo de dados (PostgreSQL)

### Tabela: profissional

```sql
CREATE TABLE profissional (
  id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  nome                TEXT NOT NULL,
  evolution_instance  TEXT NOT NULL UNIQUE,  -- nome da instância na Evolution API
  google_calendar_id  TEXT NOT NULL,         -- ID do calendário compartilhado
  criado_em           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

*Uma linha por consultório. No MVP, haverá poucos registros inseridos manualmente.*

---

### Tabela: agenda_config

```sql
CREATE TABLE agenda_config (
  id                      UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  profissional_id         UUID NOT NULL REFERENCES profissional(id),
  -- Horário de funcionamento por dia da semana (0=domingo … 6=sábado)
  -- NULL = dia não atendido
  segunda_inicio          TIME,
  segunda_fim             TIME,
  terca_inicio            TIME,
  terca_fim               TIME,
  quarta_inicio           TIME,
  quarta_fim              TIME,
  quinta_inicio           TIME,
  quinta_fim              TIME,
  sexta_inicio            TIME,
  sexta_fim               TIME,
  sabado_inicio           TIME,
  sabado_fim              TIME,
  domingo_inicio          TIME,
  domingo_fim             TIME,
  slot_duracao_minutos    INT NOT NULL DEFAULT 30,
  timezone                TEXT NOT NULL DEFAULT 'America/Sao_Paulo',
  lembrete_horas_antes    INT NOT NULL DEFAULT 24
);
```

*Folgas e feriados NÃO ficam aqui — o profissional os cria diretamente no Google Calendar.*

---

### Tabela: paciente

```sql
CREATE TABLE paciente (
  id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  profissional_id   UUID NOT NULL REFERENCES profissional(id),
  numero_whatsapp   TEXT NOT NULL,          -- formato: 5521999999999
  nome              TEXT,                   -- preenchido quando o paciente informa
  criado_em         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  UNIQUE(profissional_id, numero_whatsapp)
);
```

---

### Tabela: agendamento

```sql
CREATE TABLE agendamento (
  id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  paciente_id       UUID NOT NULL REFERENCES paciente(id),
  profissional_id   UUID NOT NULL REFERENCES profissional(id),
  event_id_google   TEXT NOT NULL UNIQUE,   -- ID retornado pelo events.insert
  consulta_em       TIMESTAMPTZ NOT NULL,   -- quando é a consulta (UTC)
  status            TEXT NOT NULL DEFAULT 'PENDENTE',
  -- PENDENTE | LEMBRETE_ENVIADO | CONFIRMADO | CANCELADO
  origem            TEXT NOT NULL DEFAULT 'BOT',
  -- BOT | MANUAL (inserção direta pelo operador)
  criado_em         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  atualizado_em     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_agendamento_consulta_em ON agendamento(consulta_em);
CREATE INDEX idx_agendamento_status ON agendamento(status);
```

---

### Tabela: conversa_estado

```sql
CREATE TABLE conversa_estado (
  paciente_id         UUID PRIMARY KEY REFERENCES paciente(id),
  estado              TEXT NOT NULL DEFAULT 'INICIO',
  -- INICIO | MENU | ESCOLHENDO_HORARIO | CONFIRMANDO | AGENDADO
  -- AGUARDANDO_CONFIRMACAO_LEMBRETE | AGUARDANDO_CANCELAMENTO | ESCALONADO
  dados_temporarios   JSONB,
  -- Armazena dados em trânsito durante o fluxo, ex:
  -- { "slots_exibidos": [...], "slot_escolhido": "2025-06-10T09:00:00-03:00" }
  atualizado_em       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

---

### Tabela: mensagem_log

```sql
CREATE TABLE mensagem_log (
  id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  paciente_id       UUID REFERENCES paciente(id),
  message_id        TEXT NOT NULL,          -- messageId da Evolution (para deduplicação)
  direcao           TEXT NOT NULL,          -- ENTRADA | SAIDA
  conteudo          TEXT NOT NULL,
  estado_antes      TEXT,
  estado_depois     TEXT,
  registrado_em     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_mensagem_log_message_id ON mensagem_log(message_id);
```

---

## 8. Pseudocódigo com lógicas explícitas

Esta seção descreve a lógica de cada módulo crítico em pseudocódigo detalhado. O objetivo é que qualquer desenvolvedor possa implementar sem ambiguidade.

---

### 8.1 Handler do webhook (`http/handlers/webhook.rs`)

```
FUNÇÃO handle_webhook(request: Request, state: AppState) -> HTTP 200

  // Passo 1: Deserializar payload
  payload = deserializar JSON do body da request
  SE falha na deserialização:
    logar erro
    retornar HTTP 200 (não deixar Evolution reenviar por erro de parse)

  // Passo 2: Filtros rápidos (sincrônicos, antes de spawnar task)
  SE payload.key.fromMe == true:
    retornar HTTP 200  // ignorar mensagens enviadas pelo próprio bot

  SE payload.messageType != "conversation" E payload.messageType != "extendedTextMessage":
    retornar HTTP 200  // ignorar áudios, imagens, stickers, etc.

  numero = extrair número do remetente de payload.key.remoteJid
  // formato esperado: "5521999999999@s.whatsapp.net" → extrair "5521999999999"

  texto = extrair texto da mensagem
  message_id = payload.key.id

  // Passo 3: Responder HTTP 200 IMEDIATAMENTE
  // A partir daqui, todo processamento é em background
  tokio::spawn(processar_mensagem(state, numero, texto, message_id))

  retornar HTTP 200

---

FUNÇÃO ASYNC processar_mensagem(state, numero, texto, message_id)

  // Passo 1: Idempotência
  é_novo = cache.set_if_not_exists("msgid:" + message_id, TTL=24h)
  SE NÃO é_novo:
    logar "mensagem duplicada ignorada: " + message_id
    retornar

  // Passo 2: Identificar/criar paciente
  paciente = db.upsert_paciente(numero, profissional_id)
  // upsert: se não existe, cria com nome=NULL; retorna o registro

  // Passo 3: Carregar estado atual da conversa
  estado_atual = db.get_estado(paciente.id)
  SE estado_atual == NULL:
    estado_atual = EstadoConversa::Inicio

  // Passo 4: Logar mensagem de entrada
  db.inserir_log(paciente.id, message_id, ENTRADA, texto, estado_atual, NULL)

  // Passo 5: Passar pela máquina de estados
  (novo_estado, resposta) = fsm.processar(estado_atual, texto, paciente, state)

  // Passo 6: Salvar novo estado
  db.set_estado(paciente.id, novo_estado)

  // Passo 7: Logar saída
  db.inserir_log(paciente.id, message_id + "_resp", SAIDA, resposta, estado_atual, novo_estado)

  // Passo 8: Enviar resposta ao paciente
  evolution_client.send_text(numero, resposta)
```

---

### 8.2 Máquina de estados (`fsm/mod.rs` e `fsm/states.rs`)

```
FUNÇÃO processar(estado, texto, paciente, state) -> (EstadoConversa, String)

  // Verificação de escalonamento em qualquer estado
  intencao_global = intent.classificar(texto)
  SE intencao_global == Intencao::Atendente:
    retornar (EstadoConversa::Escalonado, templates::ESCALONADO)

  // Despachar para o handler do estado atual
  MATCH estado:
    EstadoConversa::Inicio          → handle_inicio(texto, paciente, state)
    EstadoConversa::Menu            → handle_menu(texto, paciente, state)
    EstadoConversa::EscolhendoHorario → handle_escolhendo_horario(texto, paciente, state)
    EstadoConversa::Confirmando     → handle_confirmando(texto, paciente, state)
    EstadoConversa::Agendado        → handle_agendado(texto, paciente, state)
    EstadoConversa::AguardandoConfirmacaoLembrete → handle_lembrete(texto, paciente, state)
    EstadoConversa::AguardandoCancelamento → handle_cancelamento(texto, paciente, state)
    EstadoConversa::Escalonado      → handle_escalonado(texto, paciente, state)

---

FUNÇÃO ASYNC handle_inicio(texto, paciente, state) -> (EstadoConversa, String)
  // Qualquer mensagem no estado inicial → exibir menu
  retornar (EstadoConversa::Menu, templates::BOAS_VINDAS_MENU)

---

FUNÇÃO ASYNC handle_menu(texto, paciente, state) -> (EstadoConversa, String)
  intencao = intent.classificar(texto)

  MATCH intencao:
    Intencao::Agendar OU EscolherOpcao(1):
      slots = calendar.calcular_slots_livres(state.config, state.calendar_id, dias=7)
      SE slots está vazio:
        retornar (EstadoConversa::Menu, templates::SEM_HORARIOS)

      // Pegar até 5 slots
      slots_exibidos = slots[..5]

      // Salvar slots nos dados temporários do estado para validar escolha depois
      db.set_dados_temporarios(paciente.id, { "slots_exibidos": slots_exibidos })

      mensagem = templates::formatar_lista_horarios(slots_exibidos)
      retornar (EstadoConversa::EscolhendoHorario, mensagem)

    Intencao::Cancelar OU EscolherOpcao(2):
      agendamento = db.buscar_proximo_agendamento(paciente.id)
      SE agendamento == NULL:
        retornar (EstadoConversa::Menu, templates::SEM_AGENDAMENTO_PARA_CANCELAR)

      db.set_dados_temporarios(paciente.id, { "agendamento_id": agendamento.id })
      mensagem = templates::formatar_confirmacao_cancelamento(agendamento)
      retornar (EstadoConversa::AguardandoCancelamento, mensagem)

    _:
      retornar (EstadoConversa::Menu, templates::MENU_OPCAO_INVALIDA)

---

FUNÇÃO ASYNC handle_escolhendo_horario(texto, paciente, state) -> (EstadoConversa, String)
  intencao = intent.classificar(texto)

  SE intencao == Intencao::EscolherOpcao(n) E n >= 1:
    dados = db.get_dados_temporarios(paciente.id)
    slots = dados["slots_exibidos"]

    SE n > slots.len():
      retornar (EstadoConversa::EscolhendoHorario, templates::OPCAO_INVALIDA_ESCOLHA_NOVAMENTE)

    slot_escolhido = slots[n - 1]
    db.set_dados_temporarios(paciente.id, {
      "slots_exibidos": slots,
      "slot_escolhido": slot_escolhido
    })
    mensagem = templates::formatar_confirmacao_agendamento(slot_escolhido)
    retornar (EstadoConversa::Confirmando, mensagem)

  SE intencao == Intencao::Cancelar OU Intencao::Negar:
    db.limpar_dados_temporarios(paciente.id)
    retornar (EstadoConversa::Menu, templates::OPERACAO_CANCELADA_MENU)

  retornar (EstadoConversa::EscolhendoHorario, templates::ESCOLHA_NUMERO_VALIDO)

---

FUNÇÃO ASYNC handle_confirmando(texto, paciente, state) -> (EstadoConversa, String)
  intencao = intent.classificar(texto)

  SE intencao == Intencao::Confirmar:
    dados = db.get_dados_temporarios(paciente.id)
    slot = dados["slot_escolhido"]
    slot_key = "lock:slot:" + formatar_slot_como_chave(slot)

    // Tentar obter o lock do slot
    obteve_lock = cache.lock_slot(slot_key, TTL=30s)
    SE NÃO obteve_lock:
      // Outro paciente está confirmando o mesmo slot agora
      retornar (EstadoConversa::Menu, templates::HORARIO_INDISPONIVEL_ESCOLHA_OUTRO)

    // Verificação final de disponibilidade (janela entre escolha e confirmação)
    disponivel = calendar.verificar_slot_livre(slot, state.calendar_id)
    SE NÃO disponivel:
      cache.unlock_slot(slot_key)
      db.limpar_dados_temporarios(paciente.id)
      retornar (EstadoConversa::Menu, templates::HORARIO_INDISPONIVEL_ESCOLHA_OUTRO)

    // Criar o evento no Google Calendar
    event_id = calendar.criar_evento(slot, paciente.nome, state.calendar_id)
    SE event_id == ERRO:
      cache.unlock_slot(slot_key)
      retornar (EstadoConversa::Confirmando, templates::ERRO_TECNICO_TENTE_NOVAMENTE)

    // Persistir o agendamento
    db.inserir_agendamento(paciente.id, event_id, slot, status=PENDENTE, origem=BOT)

    // Liberar o lock
    cache.unlock_slot(slot_key)

    // Limpar dados temporários
    db.limpar_dados_temporarios(paciente.id)

    mensagem = templates::formatar_agendamento_confirmado(slot)
    retornar (EstadoConversa::Agendado, mensagem)

  SE intencao == Intencao::Negar OU Intencao::Cancelar:
    db.limpar_dados_temporarios(paciente.id)
    retornar (EstadoConversa::Menu, templates::OPERACAO_CANCELADA_MENU)

  retornar (EstadoConversa::Confirmando, templates::CONFIRME_SIM_OU_NAO)

---

FUNÇÃO ASYNC handle_lembrete(texto, paciente, state) -> (EstadoConversa, String)
  intencao = intent.classificar(texto)
  dados = db.get_dados_temporarios(paciente.id)
  agendamento_id = dados["agendamento_id"]

  SE intencao == Intencao::Confirmar OU EscolherOpcao(1):
    db.atualizar_status(agendamento_id, CONFIRMADO)
    db.limpar_dados_temporarios(paciente.id)
    retornar (EstadoConversa::Agendado, templates::CONSULTA_CONFIRMADA)

  SE intencao == Intencao::Negar OU Intencao::Cancelar OU EscolherOpcao(2):
    agendamento = db.buscar_por_id(agendamento_id)
    calendar.cancelar_evento(agendamento.event_id_google, state.calendar_id)
    db.atualizar_status(agendamento_id, CANCELADO)
    db.limpar_dados_temporarios(paciente.id)
    retornar (EstadoConversa::Menu, templates::CONSULTA_CANCELADA)

  retornar (EstadoConversa::AguardandoConfirmacaoLembrete, templates::RESPONDA_1_OU_2)
```

---

### 8.3 Classificador de intenção (`fsm/intent.rs`)

```
FUNÇÃO classificar(texto: String) -> Intencao

  texto_lower = texto.to_lowercase().trim()

  // Opção numérica (ex: "1", "2", " 3 ")
  SE texto_lower corresponde a regex "^\d+$":
    n = parsear como inteiro
    retornar Intencao::EscolherOpcao(n)

  // Confirmação
  SE texto_lower está em ["sim", "s", "confirmar", "confirmo", "ok", "pode", "isso", "1"]:
    retornar Intencao::Confirmar

  // Negação
  SE texto_lower está em ["não", "nao", "n", "não quero", "desistir"]:
    retornar Intencao::Negar

  // Agendar
  SE texto_lower contém qualquer de ["agendar", "marcar", "consulta", "horário", "1"]:
    retornar Intencao::Agendar

  // Cancelar
  SE texto_lower contém qualquer de ["cancelar", "cancela", "desmarcar", "não vou", "nao vou"]:
    retornar Intencao::Cancelar

  // Atendente humano
  SE texto_lower contém qualquer de ["atendente", "humano", "pessoa", "falar com", "secretária"]:
    retornar Intencao::Atendente

  retornar Intencao::Desconhecida
```

---

### 8.4 Cálculo de slots livres (`calendar/slots.rs`)

```
FUNÇÃO ASYNC calcular_slots_livres(config, calendar_id, dias) -> Vec<Slot>

  agora = now() em timezone config.timezone
  fim_janela = agora + dias

  // Consultar freeBusy
  periodos_ocupados = calendar.freebusy(calendar_id, agora, fim_janela)
  // retorna: Vec<{ start: DateTime, end: DateTime }> em UTC

  slots_livres = []

  // Iterar dia a dia dentro da janela
  data_atual = agora.date()
  ENQUANTO data_atual <= fim_janela.date():

    dia_semana = data_atual.weekday()
    horario = config.horario_para_dia(dia_semana)

    SE horario == NULL:
      data_atual += 1 dia
      CONTINUAR  // dia sem atendimento

    hora_inicio = datetime(data_atual, horario.inicio, timezone=config.timezone)
    hora_fim    = datetime(data_atual, horario.fim,    timezone=config.timezone)

    // Iterar slots dentro do dia
    slot_inicio = hora_inicio
    ENQUANTO slot_inicio + config.slot_duracao < hora_fim:
      slot_fim = slot_inicio + config.slot_duracao

      // Verificar se o slot está no passado
      SE slot_inicio <= agora:
        slot_inicio = slot_fim
        CONTINUAR

      // Verificar se o slot colide com algum período ocupado
      colidiu = FALSO
      PARA CADA ocupado EM periodos_ocupados:
        SE slot_inicio < ocupado.end E slot_fim > ocupado.start:
          colidiu = VERDADEIRO
          PARAR

      SE NÃO colidiu:
        slots_livres.push(Slot { inicio: slot_inicio, fim: slot_fim })

      slot_inicio = slot_fim

    data_atual += 1 dia

  retornar slots_livres
```

---

### 8.5 Worker de lembretes (`reminder/worker.rs`)

```
FUNÇÃO ASYNC iniciar_worker(state: AppState)

  LOOP:
    AGUARDAR 15 minutos

    agora = now() UTC
    janela_inicio = agora
    janela_fim = agora + 24 horas

    // Buscar agendamentos que precisam de lembrete
    agendamentos = db.buscar_agendamentos(
      status = PENDENTE,
      consulta_em entre janela_inicio e janela_fim
    )

    PARA CADA agendamento EM agendamentos:
      paciente = db.buscar_paciente(agendamento.paciente_id)

      // Montar mensagem de lembrete
      mensagem = templates::formatar_lembrete(agendamento)

      // Enviar via Evolution
      resultado = evolution_client.send_text(paciente.numero_whatsapp, mensagem)

      SE resultado == OK:
        // Atualizar status e setar estado da conversa para aguardar resposta
        db.atualizar_status(agendamento.id, LEMBRETE_ENVIADO)
        db.set_estado(paciente.id, EstadoConversa::AguardandoConfirmacaoLembrete)
        db.set_dados_temporarios(paciente.id, { "agendamento_id": agendamento.id })
      SENÃO:
        logar erro "falha ao enviar lembrete para " + paciente.numero_whatsapp
```

---

## 9. Integrações externas

### 9.1 Evolution API

| Operação | Método | Endpoint | Quando |
|---|---|---|---|
| Enviar mensagem de texto | POST | `/message/sendText/{instance}` | Em toda resposta do bot |
| Configurar webhook | POST | `/webhook/instance` | No setup inicial de cada consultório |
| Verificar conexão | GET | `/instance/fetchInstances` | Health check do worker |

**Payload de envio:**
```json
{
  "number": "5521999999999",
  "text": "Olá! Aqui é o AgendaBot..."
}
```

**Headers obrigatórios:**
```
apikey: <EVOLUTION_API_KEY>
Content-Type: application/json
```

---

### 9.2 Google Calendar API

| Operação | Método | Endpoint | Quando |
|---|---|---|---|
| Consultar ocupação | POST | `/calendar/v3/freeBusy` | Ao calcular slots livres |
| Criar evento | POST | `/calendar/v3/calendars/{calendarId}/events` | Ao confirmar agendamento |
| Cancelar evento | DELETE | `/calendar/v3/calendars/{calendarId}/events/{eventId}` | Ao cancelar |
| Listar próximos eventos | GET | `/calendar/v3/calendars/{calendarId}/events` | No worker de lembretes (alternativa ao freeBusy) |

**Autenticação:** Service Account com escopo `https://www.googleapis.com/auth/calendar`. Token JWT gerado localmente e trocado por access token via OAuth token endpoint. Renovado automaticamente pela biblioteca `yup-oauth2`.

**Corpo mínimo do events.insert:**
```json
{
  "summary": "Consulta — [nome do paciente]",
  "description": "Agendado via WhatsApp pelo AgendaBot",
  "start": {
    "dateTime": "2025-06-10T09:00:00-03:00",
    "timeZone": "America/Sao_Paulo"
  },
  "end": {
    "dateTime": "2025-06-10T09:30:00-03:00",
    "timeZone": "America/Sao_Paulo"
  }
}
```

---

## 10. Tratamento de erros e idempotência

### Princípio geral

Erros **nunca chegam ao paciente como mensagem técnica**. O bot tem respostas pré-definidas para cada categoria de falha.

### Mapa de erros → resposta ao paciente

| Situação | Resposta ao paciente | Ação interna |
|---|---|---|
| Google Calendar indisponível | "Estamos com instabilidade. Tente novamente em instantes ou fale com o atendente." | Logar erro com stack trace |
| Slot tomado por corrida | "Este horário acabou de ser ocupado. Veja as novas opções disponíveis." | Recalcular e exibir slots |
| Evolution falha ao enviar | (silencioso — paciente não recebe nada) | Logar erro; retry automático em 30s (1 tentativa) |
| Paciente envia opção inválida | "Não entendi. Digite o número da opção desejada." | Permanecer no mesmo estado |
| DB indisponível | "Estamos com instabilidade temporária." | Logar, alertar via log de erro crítico |

### Idempotência

Toda mensagem recebida tem um `messageId` único gerado pela Evolution. Antes de qualquer processamento, o sistema verifica no Redis se aquele `messageId` já foi processado. Se sim, descarta silenciosamente. A chave expira em 24 horas.

### Retries

O worker de lembretes não reenvia se já enviou uma vez no ciclo de 15 minutos — o status `LEMBRETE_ENVIADO` serve de barreira. Um segundo lembrete (2h antes) é configurável via `lembrete_horas_antes_2` na `agenda_config`.

---

## 11. Observabilidade

### Logs

Usar o crate `tracing` com output estruturado (JSON) em produção. Cada log deve conter:

```json
{
  "timestamp": "2025-06-10T09:01:23Z",
  "level": "INFO",
  "paciente_id": "uuid",
  "message_id": "...",
  "estado_antes": "MENU",
  "estado_depois": "ESCOLHENDO_HORARIO",
  "mensagem": "transição de estado executada"
}
```

Níveis de log:
- `ERROR` — falhas em integrações externas, erros de banco, panics
- `WARN` — idempotência ativada, slot em corrida, retry
- `INFO` — transições de estado, agendamento confirmado, lembrete enviado
- `DEBUG` — payloads de entrada/saída, detalhes de autenticação Google

### Health check

`GET /health` retorna:

```json
{
  "status": "ok",
  "db": "ok",
  "redis": "ok",
  "evolution": "ok"
}
```

Cada campo pinga o serviço correspondente. Status `degraded` ou `error` se algum falhar. Usado pelo nginx para monitoramento e por ferramentas de uptime externas (ex.: UptimeRobot).

### Alertas mínimos para MVP

- Número de WhatsApp desconectado (`CONNECTION_UPDATE` com status `close`): logar como ERROR.
- Mais de 3 erros consecutivos de envio da Evolution: logar como ERROR crítico.
- Worker de lembrete falhou um ciclo inteiro: logar como ERROR.

---

## 12. Decisões técnicas registradas

Registrar decisões aqui evita reavaliá-las sem contexto no futuro.

| # | Decisão | Alternativa considerada | Motivo da escolha |
|---|---|---|---|
| 1 | Rust + axum para o backend | Node.js, Python, Go | Performance; segurança de tipos elimina categoria de bugs em lógica de estados; axum é ergonômico e bem mantido |
| 2 | Evolution API no modo Baileys para o MVP | Cloud API oficial da Meta desde o início | Custo zero para validar; mesma interface da Evolution; migração não requer reescrita do Rust |
| 3 | Google Calendar como fonte da verdade da agenda | Motor de slots próprio no PostgreSQL | Elimina a parte mais bugística do produto; profissional já usa o Google Calendar; marcação manual sobrepõe API automaticamente via freeBusy |
| 4 | Service Account para acessar o Google Calendar | OAuth 2.0 por usuário | Sem burocracia de verificação do Google; sem fluxo de consentimento; adequado para o piloto com poucos consultórios |
| 5 | Máquina de estados determinística (sem LLM na v1) | LLM para interpretar todas as mensagens | Para agendamento, determinístico é mais barato, mais rápido e nunca alucina; LLM entra como fallback de classificação de intenção em fase posterior |
| 6 | Redis para idempotência e lock de slot | Tabela no PostgreSQL | Operações atômicas (SETNX), TTL nativo, latência baixa; não polui o banco principal |
| 7 | Resposta HTTP 200 imediata + processamento em background | Processar sincronamente antes de responder | Evolution API pode ter timeout curto; processamento inclui chamadas a serviços externos; Tokio task é a solução natural em Rust async |
| 8 | PostgreSQL para estado persistente | SQLite, MySQL | Suporte a JSONB (dados temporários da conversa), transações ACID, maturidade, suporte nativo do sqlx |
