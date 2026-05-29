pub mod agendamento;
pub mod conversa;
pub mod paciente;

pub use agendamento::{Agendamento, AgendamentoStatus};
pub use conversa::{ConversaEstado, EstadoConversa};
pub use paciente::Paciente;
