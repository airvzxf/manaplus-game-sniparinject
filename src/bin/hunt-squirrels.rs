//! Hunt squirrels with the character that connects through the proxy of a
//! settings file, or without a client, with the character of an account. It
//! only works with a server on this computer.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use manaplus_game_sniparinject::{Action, Client, Servers, Squirrels, Stop, World};
use sniparinject::inject::Side;
use sniparinject::packet::Event;
use sniparinject::proxy::{Hook, Injector, Payload, Proxy, Seen};
use sniparinject::{Settings, Value, validate_settings};

const USAGE: &str = "usage: hunt-squirrels settings [minutes [account]]";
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
    fn act(&mut self, world: &World, action: Action) -> Result<(), String>;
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

    fn act(&mut self, world: &World, action: Action) -> Result<(), String> {
        if !matches!(action, Action::Walk(_))
            && let Some(packet) = place_packet(world)
        {
            self.injector.send(Side::Host, Payload::Raw(packet))?;
        }
        self.injector
            .send(Side::Node, Payload::Raw(action.packet()))
    }
}

impl Game for Client {
    fn look(&mut self) -> Result<World, String> {
        Client::look(self).cloned()
    }

    fn act(&mut self, _: &World, action: Action) -> Result<(), String> {
        self.send(&action.packet())
    }
}

/// Keeps the state of the game up to date.
struct Watch(Arc<Mutex<World>>);

impl Hook for Watch {
    fn on_event(&mut self, event: &Event, seen: &Seen) {
        let mut world = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        world.on_event(event, seen);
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

/// The packet that puts the character in its place on the screen: the client
/// does not draw the walks that it did not ask for.
fn place_packet(world: &World) -> Option<Vec<u8>> {
    let place = world.player.place()?;
    let mut packet = vec![0x88, 0];
    packet.extend(world.player.id?.to_le_bytes());
    packet.extend(place.x.to_le_bytes());
    packet.extend(place.y.to_le_bytes());
    Some(packet)
}

/// Wait for the character, then hunt until the recipe stops.
fn hunt(game: &mut impl Game, time: Duration) -> Result<(), String> {
    while game.look()?.player.hp.is_none() {}
    println!("The hunt starts.");
    let mut squirrels = Squirrels::new(Instant::now(), time);
    loop {
        let world = game.look()?;
        match squirrels.next(&world, Instant::now()) {
            Ok(Some(action)) => game.act(&world, action)?,
            Ok(None) => {}
            Err(Stop::Dead) => {
                println!("The hunt ends: the character died.");
                return Ok(());
            }
            Err(Stop::TimeUp) => {
                println!("The hunt ends: the time is up.");
                // It also ends the attack in progress.
                return game.act(&world, Action::Sit);
            }
        }
    }
}

fn run() -> Result<(), String> {
    let mut arguments = std::env::args().skip(1);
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
        return hunt(&mut log_in(settings, map, &account)?, time);
    }

    let mut proxy = Proxy::new(settings)?;
    let world = Arc::new(Mutex::new(World::default()));
    proxy.add_hook(Watch(world.clone()));
    let injector = proxy.injector("squirrels");
    thread::spawn(move || {
        if let Err(error) = hunt(&mut Proxied { world, injector }, time) {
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
