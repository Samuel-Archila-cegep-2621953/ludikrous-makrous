use clap::Parser;
use clap::command;
use tokio::sync::watch::channel;
use std::collections::VecDeque;
use std::sync::mpsc::{Sender, Receiver};

mod commands;
use commands::*;

#[derive(Debug)]
pub struct CommandPrompt {
    out_queue: VecDeque<String>,
    history: VecDeque<String>,
    waiting: Option<String>,
    sender: Sender<String>,
    receiver: Receiver<String>
}

/*
#[derive(Parser)]
#[command(name = "Ludikrous Makrous Server")]
struct AddUser {}
 */

impl CommandPrompt {
    const MAX_HISTORY: usize = 64;
    const MAX_OUT_QUEUE: usize = 16;

    ///Initializes a new CommandPrompt instance. Returns the CommandPrompt along with a Sender and Receiver to communicate with the main loop.
    pub fn new_channeled() -> (Self, (Sender<String>, Receiver<String>)) {
        let (cmd_to_main_sender, main_receive_from_cmd) = std::sync::mpsc::channel::<String>();
        let (main_to_cmd_sender, cmd_receive_from_main) = std::sync::mpsc::channel::<String>();
        (
            Self {
                out_queue: VecDeque::with_capacity(Self::MAX_OUT_QUEUE),
                history: VecDeque::with_capacity(Self::MAX_HISTORY / 2),
                waiting: None,
                sender: cmd_to_main_sender,
                receiver: cmd_receive_from_main
            },
            (
                main_to_cmd_sender,
                main_receive_from_cmd
            )
        )
    }

    ///Initializes a CommandLine instance that does not use a std::sync::mpsc channel, as it is meant to be contained directly inside the UI.
    pub fn new_contained() -> Self {
        let (sender, receiver) = std::sync::mpsc::channel();
        Self {
            out_queue: VecDeque::with_capacity(Self::MAX_OUT_QUEUE),
            history: VecDeque::with_capacity(Self::MAX_HISTORY / 2),
            sender,
            receiver
        }
    }

    pub fn tokenize<'a>(command: &'a str) -> Vec<&'a str> {
        command.split(" ").collect()
    }

    pub fn parse(&mut self, command: &str) -> CommandResult {
        let args = Self::tokenize(command);

        if args.len() == 0 {
            return CommandResult::nothing();
        }

        let cmd = CommandLine::try_parse_from(args);
        match cmd {
            //Err(err) => self.out_queue.push_back(err.to_string()),
            Err(err) =>
            /*
            Ok(command_line) => match command_line.command.execute(&mut self.sender, &mut self.receiver) {
                CommandReturn::Echo(msg) => println!("{msg}"),
                CommandReturn::Nothing => {}
            }
             */
            Ok(command_line) => match command_line.command {
                Commands::Echo { msg } => println!("{msg}"),
                Commands::Echo { msg }
            }
        }

        //let command = args[0];
        //Commands::

    }

    pub fn answer(&mut self) -> String {
        todo!()
    }

    pub fn execute_waiting(&mut self, answer: &str) {
        self.waiting = Some(answer.to_string());
    }

    pub fn len(&self) -> usize {
        self.out_queue.len()
    }
}

pub enum CommandResult {
    /// Instructs the UI to display the message and call CommandPrompt::execute_waiting to return the answer
    Wait(String),
    /// Indicates that the command finished, succesfully or not, and that the message attached should be displayed
    Finished(String),
    /// Indicates that a command finished and returns nothing.
    FinishedSilent
}

impl CommandResult {
    fn wrap(msg: &str) -> Self {
        Self::Finished(msg.to_string())
    }

    const fn nothing() -> Self {
        Self::FinishedSilent
    }
}
