CREATE TABLE IF NOT EXISTS mensagem_log (
  id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  paciente_id       UUID REFERENCES paciente(id),
  message_id        TEXT NOT NULL,
  direcao           TEXT NOT NULL,
  conteudo          TEXT NOT NULL,
  estado_antes      TEXT,
  estado_depois     TEXT,
  registrado_em     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_mensagem_log_message_id ON mensagem_log(message_id);
CREATE INDEX IF NOT EXISTS idx_mensagem_log_paciente   ON mensagem_log(paciente_id);
