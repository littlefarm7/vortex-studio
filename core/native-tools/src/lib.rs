//! Ferramentas nativas: arquivos, processos e detecção de programas.
//!
//! Este módulo impõe os limites técnicos. Quem decide se uma operação precisa
//! da autorização do usuário é o agente.

mod detect;
mod environment;
mod process;
mod workspace;

pub use detect::{detect_tools, first_working, is_installed, ToolStatus};
pub use environment::include_common_programs;
pub use process::{kill_all, run, run_with, CommandOutput, CommandSpec, LineSink};
pub use workspace::{Entry, FileError, Workspace, Written};
