pub mod gui;
pub mod cli;

pub use gui::*;
pub use cli::*;

pub struct CommandLine {
    
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd)]
pub enum UiMode {
    Cli,
    Gui,
}