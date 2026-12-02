use std::{default::Default, time::Duration};
use crate::ui::UiMode;


#[derive(Debug)]
pub struct StaticConfig {
    pub ip: String,
    pub port: u16,
    pub max_players: u16,
    pub size_x: u8,
    pub size_y: u8,
    pub server_name: String,
    pub server_desc: String,
    json_ping_answer: String,
    pub nologin: bool,
    pub id_allocator_level: u8,
    pub ui: UiMode,
    pub legacy_username_bypass: bool,
    pub requested_help: bool,
    pub inactivity_threshold: Duration
}

impl StaticConfig {
    #[inline]
    pub fn addr(&self) -> String {
        format!("{}:{}", self.ip, self.port)
    }
    
    pub fn set_ip(&mut self, ip: &str) { self.ip = ip.to_string() }
    pub fn set_port(&mut self, port: u16) { self.port = port }
    pub fn set_max_players(&mut self, max_players: u16) { self.max_players = max_players }
    pub fn set_size_x(&mut self, size_x: u8) { self.size_x = size_x }
    pub fn set_size_y(&mut self, size_y: u8) { self.size_x = size_y }
    
    #[inline]
    pub fn set_json_ping_answer(&mut self) {
        //println!("Server name: {}", self.server_name);
        //println!("Server desc: {}", self.server_desc);
        let json = format!("{{\"nom\":\"{}\",\"description\":\"{}\",\"joueurs max\":\"{}\"}}", self.server_name, self.server_desc, self.max_players);
        self.json_ping_answer = json;
    }
    
    pub fn json_ping_answer(&self) -> String {
        self.json_ping_answer.clone()
    }
}

impl Default for StaticConfig {
    fn default() -> Self {
        Self {
            ip: String::from("127.0.0.1"),
            port: 9004,
            max_players: 4,
            size_x: 8,
            size_y: 8,
            server_name: String::from("Makrouscity"),
            server_desc: String::from("A Ludikrous Makrous Server"),
            json_ping_answer: String::from("{}"),
            nologin: false,
            id_allocator_level: 0,
            ui: UiMode::Cli,
            legacy_username_bypass: false,
            requested_help: false,
            inactivity_threshold: Duration::from_secs(10),
        }
    }
}

pub struct VolatileConfig {
    pub verbosity: u8,
    
}