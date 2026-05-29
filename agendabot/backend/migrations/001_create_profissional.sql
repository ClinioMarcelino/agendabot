CREATE EXTENSION IF NOT EXISTS "pgcrypto";

CREATE TABLE IF NOT EXISTS profissional (
  id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  nome                TEXT NOT NULL,
  evolution_instance  TEXT NOT NULL UNIQUE,
  google_calendar_id  TEXT NOT NULL,
  criado_em           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO profissional (id, nome, evolution_instance, google_calendar_id)
VALUES (
  '00000000-0000-0000-0000-000000000001',
  'Profissional de Saúde',
  'consultorio-01',
  'primary'
) ON CONFLICT (id) DO NOTHING;
