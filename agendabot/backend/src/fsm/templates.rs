use crate::calendar::Slot;
use crate::domain::Agendamento;
use chrono_tz::Tz;

pub const BOAS_VINDAS_PEDIR_NOME: &str =
    "Olá! Sou o AgendaBot 👋\n\nPara começar, por favor me diga seu *nome completo*:";

pub const PEDIR_CPF: &str =
    "Obrigado! Agora informe seu *CPF* (somente números, ex: 12345678900):";

pub const CPF_INVALIDO: &str =
    "CPF inválido. Por favor, informe apenas os 11 dígitos numéricos (ex: 12345678900):";

pub const CADASTRO_CONCLUIDO: &str =
    "Cadastro realizado com sucesso!\n\nComo posso ajudar?\n\n1 - Agendar consulta\n2 - Cancelar consulta\n\nDigite o número da opção desejada.";

pub const BOAS_VINDAS_MENU: &str =
    "Olá! Sou o AgendaBot.\n\nComo posso ajudar?\n\n1 - Agendar consulta\n2 - Cancelar consulta\n\nDigite o número da opção desejada.";

pub const MENU_OPCAO_INVALIDA: &str =
    "Não entendi. Por favor, escolha uma opção:\n\n1 - Agendar consulta\n2 - Cancelar consulta";

pub const SEM_HORARIOS: &str =
    "Não encontrei horários disponíveis nos próximos dias.\nPor favor, entre em contato com o atendente.\n\nDigite *atendente* para falar com alguém.";

pub const SEM_AGENDAMENTO_PARA_CANCELAR: &str =
    "Não encontrei nenhuma consulta agendada para o seu número.\nDeseja agendar uma?\n\n1 - Agendar consulta";

pub const OPERACAO_CANCELADA_MENU: &str =
    "Operação cancelada. Como posso ajudar?\n\n1 - Agendar consulta\n2 - Cancelar consulta";

pub const OPCAO_INVALIDA_ESCOLHA_NOVAMENTE: &str =
    "Opção inválida. Por favor, escolha o número de um dos horários listados, ou digite *cancelar* para voltar ao menu.";

pub const ESCOLHA_NUMERO_VALIDO: &str =
    "Por favor, digite o número da opção desejada, ou *cancelar* para voltar ao menu.";

pub const CONFIRME_SIM_OU_NAO: &str =
    "Por favor, responda com *sim* para confirmar o agendamento ou *não* para cancelar.";

pub const CONSULTA_CONFIRMADA: &str = "Consulta confirmada! Nos vemos em breve.";

pub const CONSULTA_CANCELADA: &str =
    "Sua consulta foi cancelada.\nSe precisar, estou aqui para agendar uma nova consulta.\n\n1 - Agendar consulta";

pub const HORARIO_INDISPONIVEL_ESCOLHA_OUTRO: &str =
    "Este horário acabou de ser ocupado. Por favor, escolha outro horário ou tente novamente.";

pub const ERRO_TECNICO_TENTE_NOVAMENTE: &str =
    "Desculpe, ocorreu uma instabilidade técnica. Por favor, tente novamente em alguns instantes.";

pub const RESPONDA_1_OU_2: &str =
    "Por favor, responda:\n1 - Confirmar consulta\n2 - Cancelar consulta";

pub const ESCALONADO: &str =
    "Entendido! Um atendente entrará em contato com você em breve.";

pub const JA_AGENDADO: &str =
    "Você já possui uma consulta agendada. Deseja:\n\n1 - Ver horário\n2 - Cancelar consulta";

pub fn formatar_lista_horarios(slots: &[Slot], timezone: &str) -> String {
    let tz: Tz = timezone
        .parse()
        .unwrap_or(chrono_tz::America::Sao_Paulo);
    let mut msg = "Horários disponíveis:\n\n".to_string();

    for (i, slot) in slots.iter().enumerate() {
        let inicio_local = slot.inicio.with_timezone(&tz);
        msg.push_str(&format!(
            "{} - {} às {}\n",
            i + 1,
            inicio_local.format("%d/%m/%Y (%a)"),
            inicio_local.format("%H:%M")
        ));
    }

    msg.push_str("\nDigite o número do horário desejado ou *cancelar* para voltar ao menu.");
    msg
}

pub fn formatar_confirmacao_agendamento(slot: &Slot, timezone: &str) -> String {
    let tz: Tz = timezone
        .parse()
        .unwrap_or(chrono_tz::America::Sao_Paulo);
    let inicio_local = slot.inicio.with_timezone(&tz);

    format!(
        "Confirmar agendamento?\n\nData: {}\nHorário: {}\n\nResponda *sim* para confirmar ou *não* para cancelar.",
        inicio_local.format("%d/%m/%Y"),
        inicio_local.format("%H:%M")
    )
}

pub fn formatar_agendamento_confirmado(slot: &Slot, timezone: &str) -> String {
    let tz: Tz = timezone
        .parse()
        .unwrap_or(chrono_tz::America::Sao_Paulo);
    let inicio_local = slot.inicio.with_timezone(&tz);

    format!(
        "Consulta agendada com sucesso!\n\nData: {}\nHorário: {}\n\nVocê receberá um lembrete antes da consulta. Até lá!",
        inicio_local.format("%d/%m/%Y"),
        inicio_local.format("%H:%M")
    )
}

pub fn formatar_confirmacao_cancelamento(agendamento: &Agendamento, timezone: &str) -> String {
    let tz: Tz = timezone
        .parse()
        .unwrap_or(chrono_tz::America::Sao_Paulo);
    let consulta_local = agendamento.consulta_em.with_timezone(&tz);

    format!(
        "Deseja cancelar esta consulta?\n\nData: {}\nHorário: {}\n\nResponda *sim* para cancelar ou *não* para manter.",
        consulta_local.format("%d/%m/%Y"),
        consulta_local.format("%H:%M")
    )
}

pub fn formatar_lembrete(agendamento: &Agendamento, timezone: &str) -> String {
    let tz: Tz = timezone
        .parse()
        .unwrap_or(chrono_tz::America::Sao_Paulo);
    let consulta_local = agendamento.consulta_em.with_timezone(&tz);

    format!(
        "Lembrete: Você tem uma consulta em breve!\n\nData: {}\nHorário: {}\n\nResponda:\n1 - Confirmar presença\n2 - Cancelar consulta",
        consulta_local.format("%d/%m/%Y"),
        consulta_local.format("%H:%M")
    )
}
