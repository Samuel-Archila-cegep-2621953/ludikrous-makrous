use crate::packet_types::{from_client, from_server};
use crate::{abstract_player, utils::*};
use crate::{database::Database, utils::*};
use bytes::Bytes;
use dashmap::DashMap;
use rand::random_range;
use serde::Serialize;
use std::sync::Mutex;
use std::sync::atomic::AtomicU16;

#[derive(Copy, Clone, Debug, Serialize, PartialEq, Eq, Hash)]
pub struct Id(pub u32);

#[derive(Debug)]
pub struct AbstractPlayerStates {
    pub players: DashMap<Id, AbstractPlayer>,
    pub id_map: DashMap<[u8; 32], Id>,
    pub reverse_id_map: DashMap<Id, [u8; 32]>,
    //pub changes: Mutex<u16>,
    pub changes: AtomicU16,
}

impl AbstractPlayerStates {
    pub fn init(max_players: u16) -> Self {
        Self {
            players: DashMap::with_capacity(max_players as usize),
            id_map: DashMap::with_capacity(max_players as usize),
            reverse_id_map: DashMap::with_capacity(max_players as usize),
            changes: AtomicU16::new(0)
        }
    }

    pub fn len(&self) -> usize {
        self.players.len()
    }

    pub fn get_player_states(&self) -> Vec<bytes::Bytes> {
        let mut buf_vec: Vec<Bytes> = Vec::with_capacity(self.players.len());

        for entry in &self.players {
            buf_vec.push(from_server::PlayerUpdate::from(*entry.value()).encode());
        }

        buf_vec
    }

    pub fn total_players(&self) -> u16 {
        self.len() as u16
    }

    pub fn add_player(&mut self, player: AbstractPlayer, key: [u8; 32]) {
        self.players.insert(player.id, player);
        self.id_map.insert(key, player.id);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AbstractPlayer {
    //pub life: u8,
    pub id: Id,
    pub position: FalseVec3,
    pub health: u8,
    pub animation: u8,
    pub rotation: f32,
    pub display_name: [u8; 16],
    recv_update_obstacles: bool,
    pub last_active: std::time::Instant,
}

impl AbstractPlayer {
    pub fn new(id: Id, display_name: [u8; 16]) -> Self {
        Self {
            //life: 255,
            id: id,
            position: FalseVec3(0, 0, 0),
            health: 255,
            animation: 0,
            rotation: 0.0,
            display_name,
            recv_update_obstacles: false,
            last_active: std::time::Instant::now(),
        }
    }

    #[inline]
    pub fn update_position(&mut self, new: FalseVec3) {
        self.position.0 = new.0;
        self.position.1 = new.1;
        self.position.2 = new.2;
    }

    #[inline]
    pub fn update_health(&mut self, new_health: u8) {
        self.health = new_health;
    }

    #[inline]
    pub fn update_animation(&mut self, new_anim: u8) {
        self.animation = new_anim;
    }

    #[inline]
    pub fn update_rotation(&mut self, new_rotation: f32) {
        self.rotation = new_rotation;
    }

    #[inline]
    pub fn update_everything(&mut self, update: from_client::PlayerUpdate) {
        self.update_position(update.position_as_false_vec3());
        self.update_rotation(update.rotation);
        self.update_animation(update.animation);
        self.update_health(update.health);
        self.last_active = std::time::Instant::now();
    }
}

impl AbstractPlayerStates {
    const MAX_ID_ALLOCATION_ATTEMPTS: u8 = 128;
    pub fn database_id_allocator(
        &self,
        name: &str,
        passwd: &[u8],
        check_existance: bool,
    ) -> Option<Id> {
        let db = Database::open();

        if check_existance && !db.check_user_ok(name, passwd) {
            return None;
        }

        if let Some(id) = db.get_id(name) {
            Some(Id(id))
        } else {
            None
        }
    }

    pub fn sequential_id_allocator(
        &self,
        name: &str,
        passwd: &[u8],
        check_existance: bool,
    ) -> Option<Id> {
        let db = Database::open();

        if check_existance && !db.check_user_ok(name, passwd) {
            return None;
        }

        let len = self.len();

        if len == u32::MAX as usize {
            return None;
        }

        let new_id = len as u32 + 1;

        Some(Id(new_id))
    }

    pub fn randomized_id_allocator(
        &self,
        name: &str,
        passwd: &[u8],
        check_existance: bool,
    ) -> Option<Id> {
        let db = Database::open();

        if check_existance && !db.check_user_ok(name, passwd) {
            return None;
        }

        for _ in 0..Self::MAX_ID_ALLOCATION_ATTEMPTS {
            let candidate = random_range(1..=u32::MAX);
            if self.id_already_exists(Id(candidate)) {
                continue;
            }
            return Some(Id(candidate));
        }
        None
    }

    fn id_already_exists(&self, id: Id) -> bool {
        self.players.contains_key(&id)
    }

    pub fn allocate_id(
        &self,
        allocation_level: u8,
        name: &str,
        passwd: &[u8],
        check_existance: bool,
    ) -> Option<Id> {
        match allocation_level {
            0 => self.sequential_id_allocator(name, passwd, check_existance),
            1 => self.randomized_id_allocator(name, passwd, check_existance),
            2 => self.database_id_allocator(name, passwd, check_existance),
            _ => self.sequential_id_allocator(name, passwd, check_existance),
        }
    }

    pub fn has_changed(&self) -> bool {
        /*
        self.len() as u16
            != *self
                .changes
                .lock()
                .expect("Failed to get lock on AbstractPlayerStates.changes")
                 */
        self.len() as u16 != self.changes.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn pack_for_ui(&self) -> Vec<(Id, String)> {
        self.players
            .iter()
            .map(|p| {
                (
                    p.id,
                    str::from_utf8(&p.display_name)
                        .unwrap_or("<Non utf8>")
                        .to_string(),
                )
            })
            .collect()
    }
}
