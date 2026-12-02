use color_eyre::eyre::eyre;

use crate::config::*;
use crate::ui::UiMode;
use crate::utils::is_ip_valid;
use std::env::args;
use std::time::Duration;

const LONE_PARAMS: &[&str] = &[
    "-g",
    "--gui",
    "--no-login",
    "-n",
    "--help",
    "-h",
    "--legacy-username-bypass",
];
const SINGLE_ARG_PARAMS: &[&str] = &[
    "--ip",
    "-i",
    "--port",
    "-p",
    "--max-players",
    "-m",
    "--config",
    "-c",
    "--name",
    "-N",
    "--description",
    "-D",
    "--ui",
    "-u",
    "--inactivity-threshold",
    "-I",
];
const DOUBLE_ARG_PARAMS: &[&str] = &["--world-size", "-w"];

pub fn process_args() -> StaticConfig {
    //let argv = args().map(|s| s.as_str()).collect::<Vec<&str>>();
    //println!("Processing command line arguments ...");
    let argv = args().collect::<Vec<String>>();
    let mut cfg = StaticConfig::default();
    let argv: Vec<&str> = argv.iter().map(|s| s.as_str()).collect();

    /*
    if argv.len() <= 1 {
        return cfg;
    }
    */

    let args = group_args(argv);
    let args_len = args.len();
    //let mut name = "";
    //let mut desc = "";

    for p in args {
        match p {
            ParamType::Alone(arg) => match arg {
                "--gui" | "-g" => cfg.ui = UiMode::Gui,
                "--no-login" | "-n" => cfg.nologin = true,
                "--legacy-username-bypass" => cfg.legacy_username_bypass = true,
                "--help" | "-h" => {
                    if args_len == 1 {
                        cfg.requested_help = true
                    }
                    help_message();
                }
                _ => {}
            },
            ParamType::SingleArg(p, arg) => match p {
                "--ip" | "-i" => {
                    if is_ip_valid(arg) {
                        cfg.set_ip(arg)
                    } else {
                        eprintln!("{:?}", eyre!("Option 'IP' was not valid"));
                    }
                }
                "--port" | "-p" => {
                    let parsed = arg.parse::<u16>();
                    match parsed {
                        Ok(port) => cfg.set_port(port),
                        Err(_) => eprintln!("{:?}", eyre!("Option 'port' could not be parsed as a u16"))
                    }
                }
                "--max-players" | "-m" => {
                    let parsed = arg.parse::<u16>();
                    match parsed {
                        Ok(m) => cfg.set_max_players(m),
                        Err(_) => eprintln!("{:?}", eyre!("Option 'max-players' could not be parsed as a u16"))
                    }
                }
                "--name" | "-N" => {
                    cfg.server_name = arg.to_string();
                }
                "--description" | "-D" => {
                    cfg.server_desc = arg.to_string();
                }
                "--inactivity-threshold" | "-I" => {
                    let dur = arg.parse::<f32>();
                    if let Ok(dur) = dur && dur >= 0.0 {
                        cfg.inactivity_threshold = Duration::from_secs_f32(dur);
                        let err = eyre!("Option 'inactivity-threshold' could not be parsed as a non-negative f32");
                        eprintln!("{err:?}");
                    }
                }
                _ => {}
            },
            ParamType::DoubleArg(p, arg1, arg2) => match p {
                "--world-size" | "-w" => {
                    let parsed1 = arg1.parse::<u8>();
                    let parsed2 = arg2.parse::<u8>();

                    if parsed1.is_ok() && parsed2.is_ok() {
                        cfg.set_size_x(parsed1.unwrap());
                        cfg.set_size_y(parsed2.unwrap());
                    } else {
                        eprintln!("{:?}", eyre!("Option 'world-size' could not be parsed as a pair of u8"));
                    }
                }
                _ => {}
            },
        }
    }
    cfg.set_json_ping_answer();
    cfg
}

fn group_args(argv: Vec<&str>) -> Vec<ParamType<'_>> {
    let mut final_vec: Vec<Vec<&str>> = Vec::with_capacity(2);
    let mut tmp_vec: Vec<&str> = Vec::with_capacity(2);
    let mut next_flag: u8 = 0;

    for i in 1..argv.len() {
        if next_flag == 0 {
            match argv[i] {
                p if LONE_PARAMS.contains(&p) => final_vec.push(vec![p]),
                p if SINGLE_ARG_PARAMS.contains(&p) => {
                    next_flag = 1;
                    tmp_vec.push(p); // Pushing 🅿️
                }
                p if DOUBLE_ARG_PARAMS.contains(&p) => {
                    next_flag = 2;
                    tmp_vec.push(p);
                }
                _ => {}
            }
        } else {
            if argv[i].starts_with('-') {
                //eprintln!("Failed to parse command line arguments");
                let err = eyre!("Failed to parse command line arguments");
                eprintln!("{err:?}");
                return Vec::new();
            }
            tmp_vec.push(argv[i]);
            next_flag -= 1;
        }

        if tmp_vec.len() > 0 && next_flag == 0 {
            final_vec.push(tmp_vec.clone());
            tmp_vec = Vec::with_capacity(2);
        }
    }

    grouped_args_clean(final_vec)
}

fn grouped_args_clean(args: Vec<Vec<&str>>) -> Vec<ParamType<'_>> {
    let mut out = Vec::with_capacity(2);
    for v in args {
        if !v[0].starts_with('-') {
            let err = eyre!("Failed to parse command line arguments");
            eprintln!("{err:?}");

            return Vec::new();
        }
        match v.len() {
            1 => out.push(ParamType::Alone(v[0])),
            2 => out.push(ParamType::SingleArg(v[0], v[1])),
            3 => out.push(ParamType::DoubleArg(v[0], v[1], v[2])),
            _ => {}
        }
    }
    out
}

#[derive(Debug)]
enum ParamType<'a> {
    Alone(&'a str),
    SingleArg(&'a str, &'a str),
    DoubleArg(&'a str, &'a str, &'a str),
}

fn help_message() {
    println!(
        r#"
A Ludikrous Makrous Server, written in Rust.

    Options:
        -g, --gui:                        Shorthand for '--ui gui'. Launches a graphical user interface
        -n, --no-login:                   Disables the login requirement for players
        -h, --help:                       Prints this help message and ends the program if it was the only argument
        --legacy-username-bypass:         Allows users with a username u1, u2, u3, ... u2046, u2047 to login unconditionally

        -i, --ip <ip>:                    Sets the server's IP address (default: 127.0.0.1)
        -p, --port <port>:                Sets the server's port (default: 9004)
        -m, --max-players <u16>:          Sets the maximum amount of players that can play at once (default: 4)
        -c, --config <file>:              Sets the config file that will be used to load the server configuration.
                                              If other conflicting command line arguments are passed, the last one
                                              will take precedence
        -N, --name <name>:                Sets the server's name that will be seen by the players.(default: Makrouscity)
        -D --description <desc>:          Sets the server's description that will be seen by the players.
                                              (default: "A Ludikrous Makrous Server")
        -u, --ui <cli/gui/tui>:           Sets the UI mode to use (default: cli)
        -I, --inactivity-threshold <f32>: Defines the time a player must not have sent packets before he is removed from the
                                              server and his Id is deallocated.

        -w, --world-size <u8 u8>: Sets the world size the server will use (default: 8 by 8)

"#
    );
}
