use bincode_next::{StaticSize, decode_from_slice, decode_from_slice_static, encode_to_vec};
use color_eyre::Result;
use color_eyre::eyre::{Context, ContextCompat, WrapErr, bail, eyre};
use core::panic::PanicMessage;
use egui::Ui;
use serde::{Deserialize, Serialize};
use serde_json::error::Category::Data;
use std::{
    fs::read,
    net::SocketAddr,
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

use tokio_tungstenite::accept_async;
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
mod login;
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
                    *slow_loop_players_handle
                        .changes
                        .lock()
                        .expect("In slow loop, failed to get lock on AbstractPlayerStates.changes") // Only this loop touches AbstractPlayerStates.changes
                    = slow_loop_players_handle.len() as u16;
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

async fn accept_connections(
    listener: TcpListener,
    player_states: Arc<AbstractPlayerStates>,
    tx: broadcast::Sender<bytes::Bytes>,
) -> color_eyre::Result<()> {
    while let Ok((stream, _)) = listener.accept().await
        && player_states.total_players() < STATIC_CONFIG.max_players
    {
        let connection_state = Arc::clone(&player_states);
        tokio::spawn(legacy_handle_connections(
            stream,
            connection_state,
            tx.clone(),
        ));
    }
    // });
    Ok(())
}

async fn legacy_handle_connections(
    mut stream: TcpStream,
    state: Arc<AbstractPlayerStates>,
    tx: tokio::sync::broadcast::Sender<bytes::Bytes>,
    //) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
) -> color_eyre::Result<()> {
    //println!("NEW START!!!!!!!!!!!!!!!!!!!!!!!!!!");
    let sender = tx;

    let mut receiver = sender.subscribe();

    loop {
        let mut buf = [0u8; 512];

        match stream.read(&mut buf).await {
            Ok(read) => {
                if read == 4 {
                    println!("Ping request received");
                    answer_ping_request(&mut stream, &buf).await;
                    return Ok(());
                }

                match FromClientPacketTypes::from(buf[0]) {
                    FromClientPacketTypes::PlayerUpdate => {
                        println!("Player update received");
                        let mut update_buf = [0u8; from_client::PlayerUpdate::SIZE as usize];
                        update_buf
                            .copy_from_slice(&buf[..from_client::PlayerUpdate::SIZE as usize]);

                        //println!("Update buffer: {:?}", &buf[..64]);
                        //println!("Update buffer: {:?}", update_buf);
                        let (player_update, _): (from_client::PlayerUpdate, usize) =
                            decode_from_slice(&update_buf, DEFAULT_BINCODE_CFG)
                                .wrap_err("FAILED TO DECODE PLAYERUPDATE")?;

                        let try_id = state.id_map.get(&player_update.crypto_key);
                        if let None = try_id {
                            let err = eyre!(
                                "Received invalid crypto key: {:?}",
                                player_update.crypto_key
                            );
                            //println!("Received invalid crypto key");
                            eprintln!("{err:?}");
                            disconnect_user(&mut stream).await;
                            return Ok(());
                        }

                        let id_ref = try_id.unwrap();

                        {
                            let try_player = state.players.get_mut(&*id_ref);
                            if let None = try_player {
                                let err = eyre!("Crypto key matched up to invalid Id.");
                                eprintln!("{err:?}");
                                //bail!("Crypto key matched up to invalid Id.");
                                disconnect_user(&mut stream).await;
                                return Ok(());
                            }

                            let mut player = try_player.unwrap();
                            player.update_everything(player_update);
                        }
                        //println!("NOT BLOCKED 1");
                        send_updates(&mut stream, &mut receiver).await;

                        //println!("NOT BLOCKED 0");
                        //return Ok(());
                    }
                    FromClientPacketTypes::Login => {
                        // Login
                        println!("USER LOGGING IN");
                        let mut login_buf = [0u8; from_client::Login::SIZE as usize];
                        login_buf.copy_from_slice(&buf[..from_client::Login::SIZE as usize]);

                        let (attempt, _): (from_client::Login, usize) =
                            decode_from_slice(&login_buf, DEFAULT_BINCODE_CFG)
                                .wrap_err("Login: ailed calling decode_from_slice.")?;

                        let (uname_bytes, passwd) = (attempt.name, attempt.passwd);
                        let uname = str::from_utf8(&uname_bytes)
                            .wrap_err("Login: Failed converting username bytes to UTF-8")?
                            .trim_end_matches('\0');
                        //println!("{uname} passwd {:?}", passwd);

                        let maybe_id = state.allocate_id(
                            STATIC_CONFIG.id_allocator_level,
                            uname,
                            &passwd,
                            !STATIC_CONFIG.nologin,
                        );
                        if let Some(id) = maybe_id {
                            let key: Option<[u8; 32]> = {
                                let mut i: u16 = 0;
                                let key = loop {
                                    if i == MAX_CRYPTO_KEY_GEN_ATTEMPTS {
                                        break None;
                                    }
                                    let key = rand::random::<[u8; 32]>();
                                    if state.id_map.contains_key(&key) {
                                        continue;
                                    }
                                    i += 1;
                                    break Some(key);
                                };
                                key
                            };

                            if let None = key {
                                login_failure(&mut stream).await;
                                bail!("User login failed: Crypto key allocation failure");
                            }
                            let key = key.unwrap();
                            
                            println!("KEY {:?}", key);
                            let player = AbstractPlayer::new(id, uname_bytes);
                            {
                                state.players.insert(id, player);
                                state.id_map.insert(key, id);
                                state.reverse_id_map.insert(id, key);
                            }

                            login_success(&mut stream, id, key).await;
                            return Ok(());
                        } else {
                            login_failure(&mut stream).await;
                            bail!("User login failed: Id allocation failure.");
                        }
                        //state.allocate_id(CONFIG.id_allocator_level, name, passwd, check_existance)
                    }
                    FromClientPacketTypes::AccountCreation => {
                        bail!("AccountCreation feature not yet implemented.");
                    }
                    FromClientPacketTypes::Logout => {
                        login_failure(&mut stream).await;
                        bail!("Logging out");
                    }
                }
            }
            Err(_) => {
                login_failure(&mut stream).await;
                //return Ok(());
                bail!("Failed to read from TcpStream");
                break;
            }
        }
    }

    async fn close(stream: &mut TcpStream) {
        _ = stream.shutdown().await;
    }

    async fn login_failure(stream: &mut TcpStream) {
        println!("Sending logout packet");
        let hdr = ONE_PACKET_IN_GRAND_PACKET_HEADER;
        let mut logout_packet = [0, 1, FromServerPacketTypes::LoginFailure as u8];
        logout_packet[..2].copy_from_slice(&hdr);

        _ = stream.write(&logout_packet).await;
        _ = stream.flush().await;
        close(stream).await;
    }

    async fn login_success(stream: &mut TcpStream, id: Id, key: [u8; 32]) {
        println!("User with {:?} succesfully logged in", id);
        _ = "BI32s";
        let login_encoder = from_server::LoginSuccess::new(id, key);
        let mut packet = login_encoder.to_packet();
        //println!("pkt {:?}", packet);

        _ = stream.write_all_buf(&mut packet).await;
        _ = stream.flush().await;
        //close(stream).await;
        close(stream).await;
    }

    async fn disconnect_user(stream: &mut TcpStream) {
        let err = eyre!("Logging out user");
        eprintln!("{err:?}");
        let hdr = ONE_PACKET_IN_GRAND_PACKET_HEADER;
        let mut disconnect_packet = [0, 1, FromServerPacketTypes::Disconnect as u8];
        disconnect_packet[..2].copy_from_slice(&hdr);
        _ = "!B";

        _ = stream.write(&disconnect_packet).await;
        _ = stream.flush().await;
        close(stream).await;
    }

    async fn send_updates(stream: &mut TcpStream, rx: &mut broadcast::Receiver<bytes::Bytes>) {
        //println!("NOT BLOCKED 3");
        //println!("LEN {}", rx.len());
        let mut rx = rx.resubscribe();
        let try_updates = rx.recv().await;
        //println!("NOT BLOCKED 2");

        if let Ok(mut updates) = try_updates
            && updates.len() > 0
        {
            //println!("updates {:?}", updates);
            _ = stream.write_all_buf(&mut updates).await;
            _ = stream.flush().await;
        } else {
            println!("CLosed because len");
        }
        close(stream).await;
    }

    async fn answer_ping_request(stream: &mut TcpStream, buf: &[u8]) {
        let mut ping_buf = [0u8; 4];

        ping_buf.copy_from_slice(&buf[..4]);

        match str::from_utf8(&ping_buf) {
            Ok(ping_msg) => {
                if ping_msg != "ping" {
                    println!("killed");
                    return;
                }
            }
            Err(_) => return,
        }

        let json_ping_answer = STATIC_CONFIG.json_ping_answer();
        let _ = stream.write_all(json_ping_answer.as_bytes()).await.unwrap();
        let _ = stream.flush().await;
        close(stream).await;
    }
    //answer
    let ticker = interval(Duration::from_millis(50));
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
