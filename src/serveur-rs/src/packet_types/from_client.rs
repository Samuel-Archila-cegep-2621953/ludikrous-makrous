use serde::Deserialize;
use bincode_next::{BitPacked, Decode, Encode, StaticSize};
use crate::utils::DEFAULT_BINCODE_CFG;

#[derive(Debug, Deserialize, Decode, StaticSize)]
pub struct PlayerUpdate {
    //ty: u8,
    name: [u8; 32],
    x: f32,
    y: f32,
    z: f32,
    health: u8,
    animation: u8,
    rotation: f32
}

impl PlayerUpdate {
    pub const fn len(&self) -> usize {
        Self::PACKED_MAX_SIZE
    }
}

#[derive(Debug, Deserialize, Decode, StaticSize)]
pub struct Login {
    ty: u8,
    pub name: [u8; 16],
    pub passwd: [u8; 32],
}

impl Login {
    pub const SIZE: u8 = 49;
}


#[derive(Debug, Deserialize)]
pub struct AccountCreation {
    //ty: u8,
    name: [u8; 16],
    passwd: [u8; 32],
}

#[derive(Debug, Deserialize)]
pub struct Logout {
    //ty: u8,
    session: [u8; 32]
}