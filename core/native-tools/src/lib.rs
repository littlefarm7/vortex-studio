//! Ferramentas nativas: arquivos, processos e detecção de programas.
//!
//! Este módulo impõe os limites técnicos. Quem decide se uma operação precisa
//! da autorização do usuário é o agente.

mod detect;
mod environment;
mod process;
mod workspace;

pub use detect::{detect_tools, find_program, first_working, is_installed, ToolStatus};
#[cfg(target_os = "linux")]
pub use environment::open_external;
pub use environment::{include_common_programs, own_programs};
pub use process::{
    kill_all, open_session, run, run_with, CommandOutput, CommandSpec, LineSink, Session,
};
pub use workspace::{Entry, FileError, Workspace, Written};
