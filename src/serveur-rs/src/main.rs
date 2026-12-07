use bincode_next::{StaticSize, decode_from_slice, decode_from_slice_static, encode_to_vec};
use color_eyre::Result;
use color_eyre::eyre::{Context, ContextCompat, WrapErr, bail, eyre};
use core::panic::PanicMessage;
use egui::Ui;
use serde::{Deserialize, Serialize};
use serde_json::error::Category::Data;
use std::{
    fs::read,
    //net::SocketAddr,
    sync::{Arc, LazyLock, Mutex, OnceLock, RwLock, mpsc},
    thread::{self, Builder, JoinHandle, Thread},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    stream,
    sync::{RwLock as tokio_RwLock, broadcast, mpsc::Receiver},
    task,
    time::{interval, sleep},
};

//use tokio_tungstenite::accept_async;
mod abstract_player;
use abstract_player::*;

mod obstacles;
use obstacles::*;

mod abstract_world;
use abstract_world::*;

mod utils;
use utils::*;

mod world_grid;

mod database;
mod network;
use database::*;
mod args;
mod config;
use config::*;
mod packet_types;
use config::*;
use packet_types::*;
mod global_difficulty;
mod ui;
use ui::*;

use sha2::{self, Digest, Sha256};

use crate::{
    args::process_args,
    ui::gui::ServerGui,
    world_grid::{WorldGrid, vec_grid::VecGrid},
    network::*
};

const TIME_BEFORE_START_OBSTACLE_GEN: Duration = Duration::from_secs(3);
const MAX_CRYPTO_KEY_GEN_ATTEMPTS: u16 = 247;

pub static STATIC_CONFIG: LazyLock<StaticConfig> = LazyLock::new(|| process_args());

#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    //color_eyre::install()?;
    color_eyre::config::HookBuilder::default()
        .display_location_section(cfg!(debug_assertions))
        .install()?;
    if STATIC_CONFIG.requested_help {
        return Ok(());
    }

    /* */
    let hashed = &*Sha256::digest(b"\0");
    //let a = hex::encode(hashed);

    //let CONFIG: Config = process_args();
    let db = Database::open();
    //let r = db.user_exists("u2");
    //let p = db.password_matches("u2", hashed);
    let a = db.check_user_ok("u2", hashed);
    //println!("HS1 passwd {:?}", hashed);
    //println!("HS2 passwd {:?}", hex::encode(Sha256::digest(hashed)));
    //println!("WARNING! Using legacy username bypass");
    //println!(" {a}");
    let dummy = crate::packet_types::from_server::PlayerUpdate::init(Id(6), "mich".as_bytes());
    let enc = encode_to_vec(dummy, DEFAULT_BINCODE_CFG).unwrap();

    let addr = STATIC_CONFIG.addr();

    let listener = TcpListener::bind(&addr)
        .await
        .expect("Failed to bind TcpListener");
    println!("Listening on {addr}");

    let (tx, _rx) = tokio::sync::broadcast::channel::<bytes::Bytes>(128);

    let abstract_world = AbstractWorld::new(
        STATIC_CONFIG.size_x,
        STATIC_CONFIG.size_y,
        STATIC_CONFIG.max_players,
        tx,
    );
    let players = Arc::new(abstract_world.players);
    let world_grid = Arc::new(RwLock::new(abstract_world.world));
    //let server_time = Arc::new(abstract_world.clock);
    let obstacles_queue = Arc::new(RwLock::new(abstract_world.new_obstacles_queue));

    //let world = Arc::new(RwLock::new(abstract_world));
    let tx = abstract_world.tx.clone();

    let fast_loop_players_handle = Arc::clone(&players);
    //let fast_loop_obstacles_handle = Arc::clone(&world_grid);
    let fast_loop_obstacles_queue_handle = Arc::clone(&obstacles_queue);
    let fast_loop_tx_handle = tx.clone();

    let slow_loop_world = Arc::clone(&world_grid);
    //let slow_loop_clock = Arc::clone(&server_time);
    let slow_loop_players_handle = Arc::clone(&players);
    let slow_loop_new_queue = Arc::clone(&obstacles_queue);

    //let (ui_tx, ui_rx): (broadcast::Sender<UiMessage>, broadcast::Receiver<UiMessage>) = broadcast::channel(4);

    let (ui_sender, ui_receiver) = mpsc::channel::<UiMessage>();

    //Sending loop
    tokio::spawn(async move {
        let mut ticker = interval(Duration::from_millis(10));

        loop {
            //ticker.tick().await;
            ticker.tick().await;

            let mut collected_player_states = { fast_loop_players_handle.get_player_states() };

            let should_flush = {
                fast_loop_obstacles_queue_handle
                    .read()
                    .expect("Tried getting obstacle queue len")
                    .len()
                    > 0
            };
            //println!("NOT BLOCKED 0");
            let mut new_obstacles: Vec<bytes::Bytes> = {
                if should_flush {
                    fast_loop_obstacles_queue_handle
                        .write()
                        .expect("Tried flushing queue")
                        .flush_new_obstacles_queue()
                } else {
                    Vec::new()
                }
            };

            collected_player_states.append(&mut new_obstacles);

            let collected_states_as_bytes = build_grand_packet(collected_player_states);
            //println!("{:?}", collected_states_as_bytes);

            if !collected_states_as_bytes.is_empty() && collected_states_as_bytes.len() > 2 {
                //println!("SENT");
                _ = fast_loop_tx_handle.send(collected_states_as_bytes);
            } else {
                //println!("EMPTY COLLECTION")
            }
        }
    });

    // Obstacles
    tokio::spawn(async move {
        _ = sleep(TIME_BEFORE_START_OBSTACLE_GEN).await;
        let mut ticker = interval(Duration::from_secs(1));

        loop {
            ticker.tick().await;
            /*
            let now = {
                slow_loop_world
                    .read()
                    .expect("Failed getting time in obstacles")
                    .get_now()
            };
             */
            //println!("STEP 0");
            {
                slow_loop_world
                    .write()
                    .expect("Tried garbage collecting")
                    .garbage_collect();
            }
            // println!("STEP 1");
            let new_obstacles = {
                slow_loop_world
                    .write()
                    .expect("Poison trying to generate obstacles")
                    .generate_obstacles()
            };

            //println!("STEP 2");
            {
                slow_loop_new_queue
                    .write()
                    .expect("Poison trying to add obstacles to queue")
                    .append(new_obstacles);
            }

            {
                // Removing inactive players
                //slow_loop_players_handle.
                //let
                let mut target_ids = Vec::new();
                {
                    for pinfo in slow_loop_players_handle.players.iter_mut() {
                        if pinfo.last_active.elapsed() >= STATIC_CONFIG.inactivity_threshold {
                            target_ids.push(pinfo.id);
                        }
                    }
                }
                for id in target_ids {
                    slow_loop_players_handle.players.remove(&id); // Since its in the list, pretty much guaranteed to succeed
                    if let Some((_, crypto_key)) =
                        slow_loop_players_handle.reverse_id_map.remove(&id)
                    {
                        slow_loop_players_handle.id_map.remove(&crypto_key);
                    }
                }
                if slow_loop_players_handle.has_changed() {
                    //println!("Changes detected in players");
                    /*
                    *slow_loop_players_handle
                        .changes
                        .lock()
                        .expect("In slow loop, failed to get lock on AbstractPlayerStates.changes") // Only this loop touches AbstractPlayerStates.changes
                    = slow_loop_players_handle.len() as u16;
                     */
                    //let changes = *slow_loop_players_handle.changes.compare_exchange();
                    slow_loop_players_handle.changes.store(
                        slow_loop_players_handle.len() as u16,
                        std::sync::atomic::Ordering::Relaxed
                    );
                }
                _ = ui_sender.send(
                    UiMessage::UpdateConnectedPlayers(slow_loop_players_handle.pack_for_ui())
                );
                //todo!()
            }
            //println!("============================================");
        }
    });

    //tokio::spawn(async move {

    /*
    while let Ok((stream, _)) = listener.accept().await
        && players.total_players() < STATIC_CONFIG.max_players
    {
        let connection_state = Arc::clone(&players);
        tokio::spawn(legacy_handle_connections(
            stream,
            connection_state,
            tx.clone(),
        ));
    }
    // });
    */

    if STATIC_CONFIG.ui > UiMode::Cli {
        tokio::spawn(accept_connections(listener, players, tx));
    } else {
        // If there is no blocking ui it runs directly in main
        while let Ok((stream, _)) = listener.accept().await
            && players.total_players() < STATIC_CONFIG.max_players
        {
            let connection_state = Arc::clone(&players);
            tokio::spawn(legacy_handle_connections(
                stream,
                connection_state,
                tx.clone(),
            ));
        }
    }

    //GUI
    //thread::scope(|s| {
    if STATIC_CONFIG.ui == UiMode::Gui {
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([800.0, 600.0])
                .with_icon(ServerGui::load_icon()),
            ..Default::default()
        };

        //win_detach_console();
        #[cfg(windows)]
        unsafe {
            // More testing needed
            windows_sys::Win32::System::Console::FreeConsole();
        }
        /*
        let _ = Builder::new().name(String::from("ui loooop"))
            .spawn_scoped(s, || {
            });
             */

        _ = eframe::run_native(
            &STATIC_CONFIG.server_name.as_str(),
            options,
            Box::new(|_cc| Ok(Box::new(ServerGui::init(ui_receiver)))),
        );
    }
    //});
    Ok(())
}



#[cfg(windows)]
fn win_detach_console() {
    use windows_sys::Win32::System::Console::{FreeConsole, GetConsoleProcessList};

    unsafe {
        let mut buf = [0u32; 2];
        //If count == 1, proc only one attached to this console (launch by click)

        if GetConsoleProcessList(buf.as_mut_ptr(), 2) == 1 {
            FreeConsole();
        }
    }
}
