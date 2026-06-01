pub mod agendamento;
pub mod conversa;
pub mod log;
pub mod paciente;

pub use agendamento::{
    atualizar_status_agendamento, buscar_agendamento_por_id, buscar_proximo_agendamento_paciente,
    buscar_proximos_agendamentos, inserir_agendamento,
};
pub use conversa::{
    get_dados_temporarios, get_estado_conversa, limpar_dados_temporarios, set_dados_temporarios,
    set_estado_conversa,
};
pub use log::inserir_log;
pub use paciente::{atualizar_nome, atualizar_nome_e_cpf, buscar_paciente_por_numero, upsert_paciente};
