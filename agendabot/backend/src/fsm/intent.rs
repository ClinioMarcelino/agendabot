#[derive(Debug, PartialEq, Clone)]
pub enum Intencao {
    Agendar,
    Cancelar,
    Confirmar,
    Negar,
    EscolherOpcao(u8),
    Atendente,
    Desconhecida,
}

pub fn classificar(texto: &str) -> Intencao {
    let texto_lower = texto.trim().to_lowercase();

    // Numérico puro
    if let Ok(n) = texto_lower.trim().parse::<u8>() {
        return Intencao::EscolherOpcao(n);
    }

    // Confirmação
    if matches!(
        texto_lower.trim(),
        "sim" | "s" | "confirmar" | "confirmo" | "ok" | "pode" | "isso" | "correto" | "certo"
    ) {
        return Intencao::Confirmar;
    }

    // Negação
    if matches!(
        texto_lower.trim(),
        "não" | "nao" | "n" | "não quero" | "desistir" | "voltar" | "nao quero"
    ) {
        return Intencao::Negar;
    }

    // Atendente humano (antes de cancelar por overlap de palavras)
    if contains_any(
        &texto_lower,
        &[
            "atendente",
            "humano",
            "pessoa",
            "falar com",
            "secretária",
            "secretaria",
            "alguém",
            "alguem",
        ],
    ) {
        return Intencao::Atendente;
    }

    // Cancelar
    if contains_any(
        &texto_lower,
        &[
            "cancelar",
            "cancela",
            "desmarcar",
            "não vou",
            "nao vou",
            "desmarca",
        ],
    ) {
        return Intencao::Cancelar;
    }

    // Agendar
    if contains_any(
        &texto_lower,
        &[
            "agendar",
            "marcar",
            "consulta",
            "horário",
            "horario",
            "quero consulta",
            "quero agendar",
        ],
    ) {
        return Intencao::Agendar;
    }

    Intencao::Desconhecida
}

fn contains_any(texto: &str, palavras: &[&str]) -> bool {
    palavras.iter().any(|p| texto.contains(p))
}
