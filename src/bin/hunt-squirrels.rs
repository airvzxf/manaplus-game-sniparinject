//! Run the proxy of a settings file and hunt squirrels with the character
//! that connects through it. It only works with a server on this computer.

use std::net::IpAddr;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use manaplus_game_sniparinject::{Action, Squirrels, Stop, World};
use sniparinject::inject::Side;
use sniparinject::packet::Event;
use sniparinject::proxy::{Hook, Injector, Payload, Proxy, Seen};
use sniparinject::{Settings, Value, validate_settings};

const USAGE: &str = "usage: hunt-squirrels settings [minutes]";
/// The minutes of a hunt, unless the command line tells them.
const MINUTES: u64 = 10;
const TICK: Duration = Duration::from_millis(100);

/// Keeps the state of the game up to date.
struct Watch(Arc<Mutex<World>>);

impl Hook for Watch {
    fn on_event(&mut self, event: &Event, seen: &Seen) {
        let mut world = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        world.on_event(event, seen);
    }
}

/// The automation is only for a server of one's own.
fn check_server(settings: &Settings) -> Result<(), String> {
    let ip = settings
        .section("Server")
        .and_then(|server| server.as_map().get_str("ip"))
        .map(Value::py_str)
        .unwrap_or_default();
    if ip.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback()) {
        Ok(())
    } else {
        Err(format!(
            "Server.ip is {ip:?}: the hunt only runs on a loopback address, such as 127.0.0.1."
        ))
    }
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
fn hunt(world: &Mutex<World>, injector: &Injector, time: Duration) -> Result<(), String> {
    let send = |action: Action| injector.send(Side::Node, Payload::Raw(action.packet()));
    let look = || world.lock().unwrap_or_else(PoisonError::into_inner).clone();
    while look().player.hp.is_none() {
        thread::sleep(TICK);
    }
    println!("The hunt starts.");
    let mut squirrels = Squirrels::new(Instant::now(), time);
    loop {
        let world = look();
        match squirrels.next(&world, Instant::now()) {
            Ok(Some(action)) => {
                if !matches!(action, Action::Walk(_))
                    && let Some(packet) = place_packet(&world)
                {
                    injector.send(Side::Host, Payload::Raw(packet))?;
                }
                send(action)?;
            }
            Ok(None) => {}
            Err(Stop::Dead) => {
                println!("The hunt ends: the character died.");
                return Ok(());
            }
            Err(Stop::TimeUp) => {
                println!("The hunt ends: the time is up.");
                // It also ends the attack in progress.
                return send(Action::Sit);
            }
        }
        thread::sleep(TICK);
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
    check_server(&settings)?;
    let mut proxy = Proxy::new(settings)?;
    let world = Arc::new(Mutex::new(World::default()));
    proxy.add_hook(Watch(world.clone()));
    let injector = proxy.injector("squirrels");
    thread::spawn(move || {
        if let Err(error) = hunt(&world, &injector, Duration::from_secs(minutes * 60)) {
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
