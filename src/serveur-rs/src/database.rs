use crate::STATIC_CONFIG;
use rusqlite::{Connection, Result as DbResult, params};
use sha2::{Digest, Sha256};

const DB_PATH: &str = "assets/server.db";

#[derive(Debug)]
pub struct Database {
    connection: rusqlite::Connection,
}

#[derive(Debug, PartialEq, Eq)]
pub struct UserData {
    username: String,
    passwd: String,
    id: u32,
}

impl Database {
    pub fn open() -> Self {
        let connection = Connection::open(DB_PATH).expect("Failed to open db connection");
        {
            let mut create = connection
                .prepare(
                    "
                CREATE TABLE IF NOT EXISTS users (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    username TEXT UNIQUE NOT NULL,
                    passwd TEXT NOT NULL,
                    creation_date TEXT DEFAULT (datetime('now', 'localtime'))
                )
            ",
                )
                .expect("Table creation statement error");
            _ = create.execute([]);
        }

        Self { connection }
    }

    pub fn user_exists(&self, username: &str) -> bool {
        let mut statement = self
            .connection
            .prepare("SELECT id FROM users WHERE username = ?1")
            .expect("Db stmt err");

        statement
            .exists(params![username])
            .expect("Error verifying if user exists")
    }

    pub fn check_user_ok(&self, name: &str, passwd: &[u8]) -> bool {
        if STATIC_CONFIG.legacy_username_bypass && Self::is_legacy_guest_username(name) {
            return true;
        }
        
        if !self.user_exists(name) {
            println!("User {name} does not exist");
            return false;
        }
        if !self.password_matches(name, passwd) {
            println!("User {name}'s password does not match");
            return false;
        }

        true
    }

    ///Hashes once
    pub fn password_matches(&self, username: &str, passwd: &[u8]) -> bool {
        let mut statement = self
            .connection
            .prepare("SELECT passwd FROM users WHERE username = ?1")
            .expect("Db stmt err");
        let double_hashed_passwd = hex::encode(sha2::Sha256::digest(passwd));
        let real_passwd: String = statement
            .query_one(params![username], |row| row.get(0))
            .expect("Error getting passwd from db");

        /*
        if passwd == &*Sha256::digest(b"\0") && CONFIG.legacy_username_bypass {
            println!("Legacy usernamebypass");
            return true;
        }
         */

        //println!("oo {}\npp {}", double_hashed_passwd, real_passwd.as_str());

        double_hashed_passwd == real_passwd.as_str()
    }

    pub fn get_id(&self, username: &str) -> Option<u32> {
        let mut statement = self
            .connection
            .prepare("SELECT id FROM users WHERE username = ?1")
            .expect("Db stmt err");
        let maybe_id: Result<u32, rusqlite::Error> =
            statement.query_one([username], |row| row.get(0));
        match maybe_id {
            Ok(id) => Some(id),
            Err(_) => None,
        }
    }
    
    pub fn is_legacy_guest_username(username: &str) -> bool {
        const ALLOWED_CHARS: [char; 10] = ['u', '1', '2', '3', '4', '5', '6', '7', '8', '9'];
        
        if !username.chars().all(|c| ALLOWED_CHARS.contains(&c)) {
            println!("a");
            return false;
        }
        
        let sp = username.split('u').collect::<Vec<&str>>();
        
        if sp.len() != 2 {
            println!("n");
            return false;
        }
        
        let tp = sp[1].parse::<u16>();
        if let Err(_) = tp {
            println!("r");
            return false;
        }
        
        let p = tp.unwrap();
        if !(0..2048).contains(&p) {
            println!("g");
            return false;
        }
        
        true
    }
}
