ALTER TABLE paciente ADD COLUMN IF NOT EXISTS cpf TEXT;

CREATE UNIQUE INDEX IF NOT EXISTS idx_paciente_cpf
    ON paciente(profissional_id, cpf)
    WHERE cpf IS NOT NULL;
