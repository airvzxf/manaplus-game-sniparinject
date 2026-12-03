//! The state of the world after the packets of a real hunt: a level 40
//! character kills a squirrel on the map 011-1 of a local server, and picks
//! up what it drops. The first packet, the map login, is written by hand.

use manaplus_game_sniparinject::{Being, FloorItem, Point, World};
use sniparinject::{Event, Settings, parse_packets};

const HUNT: &str = include_str!("data/hunt.txt");
const SQUIRREL: u32 = 110_002_119;

/// The world after each packet, until `stop` is true.
fn play(stop: impl Fn(&str, &World) -> bool) -> World {
    let settings = Settings::load(concat!(env!("CARGO_MANIFEST_DIR"), "/src/settings.yml"))
        .expect("the settings load");
    let mut world = World::default();
    for line in HUNT.lines() {
        let (side, hex) = line.split_once(' ').expect("a side and the bytes");
        let data: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).expect("hexadecimal"))
            .collect();
        let parsed = parse_packets(&settings, side == "host", &data);
        assert!(parsed.error.is_none(), "{line}: {:?}", parsed.error);
        assert_eq!(parsed.events.len(), 1, "{line}");
        for event in &parsed.events {
            let Event::Packet(packet) = event else {
                panic!("the settings do not know the packet: {line}");
            };
            world.apply(packet);
        }
        if stop(line, &world) {
            return world;
        }
    }
    world
}

#[test]
fn login_tells_who_and_where_the_player_is() {
    let world = play(|line, _| line.starts_with("host 7300"));
    assert_eq!(world.player.id, Some(2_000_000));
    assert_eq!(world.player.position, Some(Point { x: 60, y: 62 }));
    assert!(world.beings.is_empty());
}

#[test]
fn squirrel_is_seen_until_it_dies() {
    let world = play(|line, _| line.starts_with("node 8900"));
    let squirrel = Being {
        kind: 1038,
        position: Point { x: 55, y: 65 },
    };
    assert_eq!(world.beings.get(&SQUIRREL), Some(&squirrel));
    assert_eq!(world.player.destination, Some(squirrel.position));

    let world = play(|line, _| line.starts_with("host 8000c77f8e0601"));
    assert_eq!(world.beings.get(&SQUIRREL), None);
    assert_eq!(world.player.blows, 2);
}

#[test]
fn dropped_items_are_seen_until_they_are_picked_up() {
    let world = play(|_, world| world.items.len() == 2);
    let item = FloorItem {
        item: 807,
        amount: 1,
        position: Point { x: 54, y: 65 },
    };
    assert_eq!(world.items.get(&3), Some(&item));
    assert!(play(|_, _| false).items.is_empty());
}
