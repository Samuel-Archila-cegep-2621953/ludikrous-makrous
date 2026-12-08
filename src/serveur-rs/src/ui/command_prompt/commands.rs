use clap::ValueEnum;
use clap::command;
use clap::Parser;

//#[repr(&)]
//#[derive(ValueEnum, Clone)]
//#[command(name = "Ludikrous Makrous Server")]
#[derive(Parser)]
#[command(no_binary_name = true)]
pub(super) struct CommandLine {
    #[command(subcommand)]
    pub(super) command: Commands
}

#[derive(clap::Subcommand, Debug)]
pub(super) enum Commands {
    /*
    AddUser {
        user: String
    },
    DeleteUser {
        user: String
    },
     */
    User {
        #[command(subcommand)]
        action: UserCommands
    },
    Kick {
        id: u16
    },
    ModifySetting {
        setting: String
    },
    Test {
        with_user: String,
    },
    Echo {
        msg: String
    }
}

#[derive(clap::Subcommand, Debug)]
pub(super) enum UserCommands {
    Add {
        user: String
    },
    Delete {
        user: String
    }
}

impl Commands {
    pub(super) fn execute(
        &self,
        sender: &mut std::sync::mpsc::Sender<String>,
        receiver: &mut std::sync::mpsc::Receiver<String>
    ) -> CommandReturn {
        match self {
            Commands::Echo { msg } => CommandReturn::Echo(msg.to_string()),
            _ => CommandReturn::Nothing
        }
    }
}

pub enum CommandReturn {
    Echo(String),
    Nothing
}

/*
#[derive(Parser)]
struct AddUser {
    user: String
}

#[derive(Parser)]
struct DeleteUser {
    user: String
}

#[derive(Parser)]
struct KickPlayer {
    id: u16
}

#[derive(Parser)]
struct ModifySetting {
    setting: String
}

#[derive(Parser)]
struct TestConnection {
    with_user: String,
}
*/

impl Commands {

}
