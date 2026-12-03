//! A client without a screen: it logs in to the game and follows what the
//! map server says.

use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use sniparinject::{Event, Settings, complete_length, parse_packets};

use crate::world::World;

/// How long to wait for an answer during the login.
const ANSWER: Duration = Duration::from_secs(10);
/// How long a look waits for news.
const TICK: Duration = Duration::from_millis(100);
/// The server closes a connection that says nothing for a while.
const KEEP_ALIVE: Duration = Duration::from_secs(10);
/// The packet that can come before the answer to the account login.
const UPDATE_HOST: u16 = 0x63;

/// The addresses of the three servers of the game.
#[derive(Clone, Copy, Debug)]
pub struct Servers {
    pub login: SocketAddr,
    pub character: SocketAddr,
    pub map: SocketAddr,
}

/// A character in the game.
#[derive(Debug)]
pub struct Client {
    settings: Settings,
    map: TcpStream,
    /// The bytes of the packet that is not complete yet.
    data: Vec<u8>,
    world: World,
    start: Instant,
    last_sent: Instant,
}

impl Client {
    /// Enter the game with the first character of an account. The settings
    /// have the protocol of the map server.
    ///
    /// # Errors
    ///
    /// A server is not on this computer, does not answer, or refuses the
    /// login.
    pub fn login(
        settings: Settings,
        servers: Servers,
        user: &str,
        password: &str,
    ) -> Result<Self, String> {
        for server in [servers.login, servers.character, servers.map] {
            if !server.ip().is_loopback() {
                return Err(format!("{server} is not on this computer."));
            }
        }

        let mut login = connect(servers.login)?;
        let mut packet = vec![0x64, 0];
        packet.extend(6_u32.to_le_bytes());
        packet.extend(text(user)?);
        packet.extend(text(password)?);
        packet.push(0);
        send(&mut login, &packet)?;
        let keys = answer(&mut login, 0x69, None)?;
        let [session, account, session_2] = [0, 4, 8].map(|at| keys.get(at..at + 4));
        let (Some(session), Some(account), Some(session_2), Some(&sex)) =
            (session, account, session_2, keys.get(42))
        else {
            return Err("The answer to the login is too short.".to_owned());
        };

        let mut character = connect(servers.character)?;
        let mut packet = vec![0x65, 0];
        packet.extend([account, session, session_2].concat());
        packet.extend([6, 0, sex]);
        send(&mut character, &packet)?;
        // The server repeats the account before the list of characters.
        read::<4>(&mut character)?;
        answer(&mut character, 0x6b, None)?;
        send(&mut character, &[0x66, 0, 0])?;
        let chosen = answer(&mut character, 0x71, Some(26))?;

        let mut map = connect(servers.map)?;
        let mut packet = vec![0x72, 0];
        packet.extend([account, &chosen[..4], session, &[0; 4]].concat());
        packet.push(sex);
        send(&mut map, &packet)?;
        map.set_read_timeout(Some(TICK)).map_err(message)?;

        let now = Instant::now();
        let mut client = Self {
            settings,
            map,
            data: Vec::new(),
            world: World {
                map: Some(map_name(&chosen[4..20])),
                ..World::default()
            },
            start: now,
            last_sent: now,
        };
        client.apply(false, &packet)?;
        Ok(client)
    }

    /// Wait a moment for news from the server, and tell the state of the
    /// game.
    ///
    /// # Errors
    ///
    /// The connection ended, or the settings can not read a packet: the
    /// start of the next one is then unknown.
    pub fn look(&mut self) -> Result<&World, String> {
        if self.last_sent.elapsed() >= KEEP_ALIVE {
            let tick = self.start.elapsed().as_millis() & u128::from(u32::MAX);
            let mut packet = vec![0x7e, 0];
            packet.extend(&tick.to_le_bytes()[..4]);
            self.send(&packet)?;
        }
        let mut buffer = [0; 4096];
        match self.map.read(&mut buffer) {
            Ok(0) => return Err("The server closed the connection.".to_owned()),
            Ok(size) => self.data.extend(&buffer[..size]),
            Err(error) if is_timeout(error.kind()) => {}
            Err(error) => return Err(message(error)),
        }
        let size = complete_length(&self.settings, true, &self.data);
        if size > 0 {
            let packets: Vec<u8> = self.data.drain(..size).collect();
            self.apply(true, &packets)?;
        }
        Ok(&self.world)
    }

    /// Send a packet to the map server.
    ///
    /// # Errors
    ///
    /// The connection ended.
    pub fn send(&mut self, packet: &[u8]) -> Result<(), String> {
        self.last_sent = Instant::now();
        send(&mut self.map, packet)
    }

    fn apply(&mut self, from_host: bool, packets: &[u8]) -> Result<(), String> {
        let parsed = parse_packets(&self.settings, from_host, packets);
        for event in &parsed.events {
            match event {
                Event::Packet(packet) => {
                    self.world.apply(packet);
                    // The character is on a new map: tell that it is loaded.
                    if from_host && matches!(packet.id, 0x73 | 0x91) {
                        self.send(&[0x7d, 0])?;
                    }
                }
                Event::Unknown(packet) => {
                    return Err(format!("The settings do not know {:#x}.", packet.id));
                }
            }
        }
        parsed.error.map_or(Ok(()), |error| Err(error.message))
    }
}

fn message(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn is_timeout(kind: ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
    )
}

fn connect(server: SocketAddr) -> Result<TcpStream, String> {
    let connection = TcpStream::connect_timeout(&server, ANSWER)
        .and_then(|stream| stream.set_read_timeout(Some(ANSWER)).map(|()| stream));
    connection.map_err(|error| format!("{server}: {error}"))
}

fn send(stream: &mut TcpStream, packet: &[u8]) -> Result<(), String> {
    stream.write_all(packet).map_err(message)
}

fn read<const SIZE: usize>(stream: &mut TcpStream) -> Result<[u8; SIZE], String> {
    let mut bytes = [0; SIZE];
    stream.read_exact(&mut bytes).map_err(message)?;
    Ok(bytes)
}

/// A name or a password: 24 bytes that end with a zero.
fn text(text: &str) -> Result<[u8; 24], String> {
    let mut bytes = [0; 24];
    bytes[..23]
        .get_mut(..text.len())
        .ok_or("The user and the password have 23 bytes at most.")?
        .copy_from_slice(text.as_bytes());
    Ok(bytes)
}

/// The name of a map, up to the first zero.
fn map_name(bytes: &[u8]) -> String {
    let name = bytes.split(|&byte| byte == 0).next().unwrap_or_default();
    String::from_utf8_lossy(name).into_owned()
}

/// Read the packet with this id, without its header. Without a size, the
/// packet tells its length after the id.
fn answer(stream: &mut TcpStream, id: u16, size: Option<usize>) -> Result<Vec<u8>, String> {
    loop {
        let found = u16::from_le_bytes(read(stream)?);
        if found != id && found != UPDATE_HOST {
            let [code] = read(stream)?;
            return Err(format!(
                "The server refused the login: {found:#x}, code {code}."
            ));
        }
        let size = match size {
            Some(size) if found == id => size,
            _ => usize::from(u16::from_le_bytes(read(stream)?)).saturating_sub(4),
        };
        let mut body = vec![0; size];
        stream.read_exact(&mut body).map_err(message)?;
        if found == id {
            return Ok(body);
        }
    }
}
