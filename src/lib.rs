// i like talking with myself
// for tests, put tor\tor.exe into root
// use rustfmt with max_width=200, e.g. cargo fmt -- --config max_width=120
use socks::Socks5Stream;
use std::{
    collections::HashMap,
    net::{TcpListener, TcpStream},
    process::Child,
};
pub(crate) use utils::*;

use crate::acserver::{ConnList, RoomList};

pub mod acclient;
pub mod acserver;
#[cfg(test)]
mod tests;
pub mod utils;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + 'static>>;

pub struct ACClient {
    tor: Child,
    tor_control: TcpStream,
    onion_addr: String,
    server: Socks5Stream,
    nickname: String,
    username: String,
    realname: String,
}

pub struct ACServer {
    servername: String, // example: someuniquename.castellum
    date: String,
    listener: TcpListener,
    conns: ConnList,
    rooms: RoomList,
}
