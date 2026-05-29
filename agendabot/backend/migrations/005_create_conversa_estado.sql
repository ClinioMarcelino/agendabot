CREATE TABLE IF NOT EXISTS conversa_estado (
  paciente_id         UUID PRIMARY KEY REFERENCES paciente(id),
  estado              TEXT NOT NULL DEFAULT 'INICIO',
  dados_temporarios   JSONB,
  atualizado_em       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
