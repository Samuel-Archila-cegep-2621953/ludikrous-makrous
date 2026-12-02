use futures_util::{SinkExt, StreamExt};
use serde::{Serialize, Deserialize};
use std::{
    net::SocketAddr,
    sync::Arc,
    time::Duration
};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::broadcast,
    time::interval
};

use crate::abstract_player::AbstractPlayerStates;
use crate::STATIC_CONFIG;
use crate::*;

pub async fn accept_connections(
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

pub async fn legacy_handle_connections(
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