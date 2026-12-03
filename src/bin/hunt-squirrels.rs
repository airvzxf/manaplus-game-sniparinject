//! Hunt squirrels with the character that connects through the proxy of a
//! settings file, or without a client, with the character of an account. It
//! only works with a server on this computer.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use manaplus_game_sniparinject::{Action, Client, Player, Servers, Squirrels, Stop, Walls, World};
use sniparinject::inject::Side;
use sniparinject::packet::Event;
use sniparinject::proxy::{Hook, Injector, Payload, Proxy, Seen};
use sniparinject::{Settings, Value, validate_settings};

const USAGE: &str = "usage: hunt-squirrels [--map file.wlk] settings [minutes [account]]";
/// The minutes of a hunt, unless the command line tells them.
const MINUTES: u64 = 10;
const TICK: Duration = Duration::from_millis(100);
/// The ports of the servers that come before the one of the map.
const LOGIN_PORT: u16 = 6901;
const CHARACTER_PORT: u16 = 6122;

/// A game to hunt in.
trait Game {
    /// Wait a moment, then tell the state of the game.
    fn look(&mut self) -> Result<World, String>;
    fn act(&mut self, action: Action) -> Result<(), String>;
}

/// The game of a client that plays through the proxy.
struct Proxied {
    world: Arc<Mutex<World>>,
    injector: Injector,
}

impl Game for Proxied {
    fn look(&mut self) -> Result<World, String> {
        thread::sleep(TICK);
        let world = self.world.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(world.clone())
    }

    fn act(&mut self, action: Action) -> Result<(), String> {
        self.injector
            .send(Side::Node, Payload::Raw(action.packet()))
    }
}

impl Game for Client {
    fn look(&mut self) -> Result<World, String> {
        Client::look(self).cloned()
    }

    fn act(&mut self, action: Action) -> Result<(), String> {
        self.send(&action.packet())
    }
}

/// Keeps the state of the game up to date, and shows the walks of the recipe
/// in the client.
struct Watch {
    world: Arc<Mutex<World>>,
    /// The newest connection, the one that the injector writes to.
    connection: u64,
    /// The recipe asked for the last walk, not the client.
    walks: bool,
    injector: Injector,
}

impl Hook for Watch {
    fn on_event(&mut self, event: &Event, seen: &Seen) {
        if seen.connection < self.connection {
            return;
        }
        self.connection = seen.connection;
        let mut world = self.world.lock().unwrap_or_else(PoisonError::into_inner);
        world.on_event(event, seen);
        let Event::Packet(packet) = event else {
            return;
        };
        match (packet.from_host, packet.id) {
            (false, 0x85) => self.walks = seen.injected,
            (true, 0x87) if self.walks => {
                if let Some(packet) = walk_packet(&world.player) {
                    // It only fails when the proxy stops.
                    let _ = self.injector.send(Side::Host, Payload::Raw(packet));
                }
            }
            _ => {}
        }
    }
}

/// The address of the map server. The automation is only for a server of
/// one's own.
fn map_server(settings: &Settings) -> Result<SocketAddr, String> {
    let option = |name| {
        settings
            .section("Server")
            .and_then(|server| server.as_map().get_str(name))
            .map(Value::py_str)
            .unwrap_or_default()
    };
    let ip = option("ip");
    let Some(address) = ip.parse::<IpAddr>().ok().filter(IpAddr::is_loopback) else {
        return Err(format!(
            "Server.ip is {ip:?}: the hunt only runs on a loopback address, such as 127.0.0.1."
        ));
    };
    let port = option("port");
    let port = port
        .parse()
        .map_err(|_| format!("Server.port is {port:?}: the hunt needs one port."))?;
    Ok(SocketAddr::new(address, port))
}

/// Log in with the `user` and the `password` of a YAML or JSON file.
fn log_in(settings: Settings, map: SocketAddr, path: &str) -> Result<Client, String> {
    let account = Settings::load(path)?;
    let option = |name| {
        account
            .section(name)
            .map(Value::py_str)
            .ok_or_else(|| format!("{path} needs `{name}`."))
    };
    let local = |port| SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let servers = Servers {
        login: local(LOGIN_PORT),
        character: local(CHARACTER_PORT),
        map,
    };
    Client::login(settings, servers, &option("user")?, &option("password")?)
}

/// The packet that makes the character walk on the screen: the client does not
/// draw the walks that it did not ask for.
fn walk_packet(player: &Player) -> Option<Vec<u8>> {
    let (from, to) = (player.position?, player.destination?);
    let walk = [from.x, from.y, to.x, to.y]
        .into_iter()
        .fold(0, |walk, axis| walk << 10 | u64::from(axis));
    let mut packet = vec![0x86, 0];
    packet.extend(player.id?.to_le_bytes());
    packet.extend(&walk.to_be_bytes()[3..]);
    // A byte that the client ignores, and the tick of the server.
    packet.extend([0; 5]);
    Some(packet)
}

/// The walls of the map where the character is: its file is beside the one of
/// the command line.
fn next_map(first: &Path, name: &str) -> Option<Walls> {
    Walls::load_beside(first, name)
        .inspect_err(|error| eprintln!("The hunt goes on without the walls: {error}"))
        .ok()
}

/// Wait for the character, then hunt until the recipe stops.
fn hunt(game: &mut impl Game, time: Duration, map: Option<&Path>) -> Result<(), String> {
    let mut walls = map.map(Walls::load).transpose()?;
    let mut world = game.look()?;
    while world.player.hp.is_none() {
        world = game.look()?;
    }
    // Behind the proxy, nothing else tells that the map is another one.
    if let (None, Some(map), Some(place)) = (&world.map, &walls, world.player.position)
        && map.routes(place).is_none()
    {
        eprintln!(
            "The hunt goes on without the walls: the character is at ({}, {}), a wall of the map of --map.",
            place.x, place.y
        );
        walls = None;
    }
    println!("The hunt starts.");
    let mut squirrels = Squirrels::new(Instant::now(), time);
    squirrels.enter(walls);
    let mut name = None;
    loop {
        let world = game.look()?;
        if world.map != name {
            name.clone_from(&world.map);
            squirrels.enter(
                map.zip(name.as_deref())
                    .and_then(|(map, name)| next_map(map, name)),
            );
        }
        match squirrels.next(&world, Instant::now()) {
            Ok(Some(action)) => game.act(action)?,
            Ok(None) => {}
            Err(Stop::Dead) => {
                println!("The hunt ends: the character died.");
                return Ok(());
            }
            Err(Stop::TimeUp) => {
                println!("The hunt ends: the time is up.");
                // It also ends the attack in progress.
                return game.act(Action::Sit);
            }
        }
    }
}

fn run() -> Result<(), String> {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let walls = match arguments.iter().position(|it| it == "--map") {
        Some(option) if option + 1 < arguments.len() => {
            arguments.remove(option);
            Some(PathBuf::from(arguments.remove(option)))
        }
        Some(_) => return Err(USAGE.to_owned()),
        None => None,
    };
    let mut arguments = arguments.into_iter();
    let path = arguments.next().ok_or(USAGE)?;
    let minutes = match arguments.next() {
        Some(minutes) => minutes.parse::<u32>().map_err(|_| USAGE)?.into(),
        None => MINUTES,
    };

    let settings = Settings::load(path)?;
    validate_settings(settings.root())?;
    let map = map_server(&settings)?;
    let time = Duration::from_secs(minutes * 60);
    if let Some(account) = arguments.next() {
        return hunt(
            &mut log_in(settings, map, &account)?,
            time,
            walls.as_deref(),
        );
    }

    let mut proxy = Proxy::new(settings)?;
    let world = Arc::new(Mutex::new(World::default()));
    proxy.add_hook(Watch {
        world: world.clone(),
        connection: 0,
        walks: false,
        injector: proxy.injector("walks"),
    });
    let injector = proxy.injector("squirrels");
    thread::spawn(move || {
        if let Err(error) = hunt(&mut Proxied { world, injector }, time, walls.as_deref()) {
            eprintln!("{error}");
        }
    });
    proxy.run()
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
