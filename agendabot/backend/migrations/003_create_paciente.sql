CREATE TABLE IF NOT EXISTS paciente (
  id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  profissional_id   UUID NOT NULL REFERENCES profissional(id),
  numero_whatsapp   TEXT NOT NULL,
  nome              TEXT,
  criado_em         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  UNIQUE(profissional_id, numero_whatsapp)
);

CREATE INDEX IF NOT EXISTS idx_paciente_numero ON paciente(numero_whatsapp);
