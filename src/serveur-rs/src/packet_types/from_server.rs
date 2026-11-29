use serde::Serialize;
use std::convert::From;
use bincode_next::{BitPacked, Encode, StaticSize, enc::write::SizeWriter, encode_to_vec};
use bytes::*;
use crate::{abstract_player::*, packet_types::FromServerPacketTypes};
use crate::utils::DEFAULT_BINCODE_CFG;

//#[bincode(bits = 4)]
#[derive(Debug, Serialize, Encode, StaticSize)]
pub struct PlayerUpdate {
    //#[bincode(bits = 8)]
    ty: u8,
    //#[bincode(bits = 32)]
    id: u32,
    //#[bincode(bits = 128)]
    display_name: [u8; 16],
    //#[bincode(bits = 32)]
    x: i32,
    //#[bincode(bits = 32)]
    y: i32,
    //#[bincode(bits = 32)]
    z: i32,
    //#[bincode(bits = 8)]
    health: u8,
    //#[bincode(bits = 8)]
    animation: u8,
    //#[bincode(bits = 32)]
    rotation: f32
}

#[derive(Debug, Serialize, Encode)]
pub struct LoginSuccess {
    ty: u8,
    id: u32,
    crypto_key: [u8; 32]
}

impl LoginSuccess {
    #[inline]
    pub fn new(id: Id, key: [u8; 32]) -> Self {
        Self {
            ty: FromServerPacketTypes::LoginSuccess as u8,
            id: id.0,
            crypto_key: key
        }
    }
    
    #[inline]
    fn encode(self) -> Vec<u8> {
        encode_to_vec(self, DEFAULT_BINCODE_CFG).expect("Failed to encode LoginSuccess")
    }
    
    #[inline]
    pub fn to_packet(self) -> Bytes {
        let mut size_header = encode_to_vec(1u16, DEFAULT_BINCODE_CFG).expect("Failed to encode 32 😭");
        println!("hdr {:?}", size_header);
        let mut encoded = self.encode();
        println!("Enc {:?}", encoded);
        size_header.append(&mut encoded);
        println!("FIN {:?}", size_header);
        Bytes::from(size_header)
    }
}

#[derive(Debug, Serialize, Encode)]
pub struct LoginFailure {
    ty: u8,
}

#[derive(Debug, Serialize, Encode)]
pub struct ObstacleUpdate {
    ty: u8,
}

#[derive(Debug, Serialize, Encode)]
pub struct Logout {
    ty: u8,
}


impl From<AbstractPlayer> for PlayerUpdate {
    fn from(item: AbstractPlayer) -> Self {
        Self {
            ty: FromServerPacketTypes::PlayerUpdate as u8,
            id: item.id.0,
            display_name: item.display_name,
            x: item.position.0,
            y: item.position.1,
            z: item.position.2,
            health: item.health,
            animation: item.animation,
            rotation: item.rotation
        }
    }
}

impl PlayerUpdate {
    #[inline]
    pub fn encode(self) -> Bytes {
        let vec = encode_to_vec(self,  DEFAULT_BINCODE_CFG).expect("Failed encoding from_server::PlayerUpdate");
        //println!("Player update: {:?}", vec);
        Bytes::from(vec)
    }
    
    pub fn init(id: Id, name: &[u8]) -> Option<Self> {
        let name = <[u8; 16]>::try_from(name);
        match name {
            Ok(name) => {
                Some(Self {
                    ty: FromServerPacketTypes::PlayerUpdate as u8,
                    id: id.0,
                    display_name: name,
                    x: 0,
                    y: 0,
                    z: 0,
                    health: 255,
                    animation: 3,
                    rotation: 0.0
                })
            }
            Err(_) => None
        }
    }
    
    pub const SIZE: usize = 39;
}