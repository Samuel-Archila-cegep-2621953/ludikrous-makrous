use std::sync::mpsc;

pub mod cli;
pub mod gui;

pub use cli::*;
pub use gui::*;

pub struct CommandLine {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd)]
pub enum UiMode {
    Cli,
    Gui,
}
