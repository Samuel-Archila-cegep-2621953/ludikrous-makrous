use std::collections::VecDeque;
use std::sync::mpsc;

use crate::abstract_player::*;

pub mod cli;
pub mod command_prompt;
pub mod gui;

pub use cli::*;
pub use command_prompt::*;
pub use gui::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd)]
pub enum UiMode {
    Cli,
    Gui,
}

#[derive(Debug, Clone)]
pub enum UiMessage {
    UpdateConnectedPlayers(Vec<(Id, String)>),
    PipeStdout(String),
}

pub struct CommandLine {
    command_history: VecDeque<String>,
}
