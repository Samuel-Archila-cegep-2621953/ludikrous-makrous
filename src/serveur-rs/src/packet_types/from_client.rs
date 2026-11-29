use serde::Deserialize;
use bincode_next::{BitPacked, Decode, Encode, StaticSize};
use crate::utils::{DEFAULT_BINCODE_CFG, FalseVec3};

#[derive(Debug, Deserialize, Decode, StaticSize)]
pub struct PlayerUpdate {
    ty: u8,
    pub crypto_key: [u8; 32],
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub health: u8,
    pub animation: u8,
    pub rotation: f32
}

impl PlayerUpdate {
    pub const SIZE: u8 = 1 + 32 + 4 + 4 + 4 + 1 + 1 + 4;
}

impl PlayerUpdate {
    #[inline]
    pub fn position_as_false_vec3(&self) -> FalseVec3 {
        FalseVec3(self.x, self.y, self.z)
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