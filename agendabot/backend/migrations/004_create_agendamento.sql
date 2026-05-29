CREATE TABLE IF NOT EXISTS agendamento (
  id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  paciente_id       UUID NOT NULL REFERENCES paciente(id),
  profissional_id   UUID NOT NULL REFERENCES profissional(id),
  event_id_google   TEXT NOT NULL UNIQUE,
  consulta_em       TIMESTAMPTZ NOT NULL,
  status            TEXT NOT NULL DEFAULT 'PENDENTE',
  origem            TEXT NOT NULL DEFAULT 'BOT',
  criado_em         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  atualizado_em     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_agendamento_consulta_em ON agendamento(consulta_em);
CREATE INDEX IF NOT EXISTS idx_agendamento_status      ON agendamento(status);
CREATE INDEX IF NOT EXISTS idx_agendamento_paciente    ON agendamento(paciente_id);
