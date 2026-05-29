CREATE TABLE IF NOT EXISTS agenda_config (
  id                      UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  profissional_id         UUID NOT NULL REFERENCES profissional(id),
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
  lembrete_horas_antes    INT NOT NULL DEFAULT 24,
  UNIQUE(profissional_id)
);

INSERT INTO agenda_config (
  profissional_id,
  segunda_inicio, segunda_fim,
  terca_inicio,   terca_fim,
  quarta_inicio,  quarta_fim,
  quinta_inicio,  quinta_fim,
  sexta_inicio,   sexta_fim
) VALUES (
  '00000000-0000-0000-0000-000000000001',
  '08:00', '18:00',
  '08:00', '18:00',
  '08:00', '18:00',
  '08:00', '18:00',
  '08:00', '18:00'
) ON CONFLICT (profissional_id) DO NOTHING;
