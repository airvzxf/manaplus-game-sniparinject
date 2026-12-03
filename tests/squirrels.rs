//! The decisions of the squirrel recipe, without a game.

use std::time::{Duration, Instant};

use manaplus_game_sniparinject::{Action, Being, FloorItem, Point, Squirrels, Stop, World};

const SQUIRREL: u32 = 110_002_119;
const FAR: Point = Point { x: 55, y: 65 };
const HERE: Point = Point { x: 60, y: 62 };

/// A healthy character and a squirrel.
fn world(squirrel: Point) -> World {
    let mut world = World::default();
    world.player.position = Some(HERE);
    world.player.hp = Some(900);
    world.player.max_hp = Some(900);
    let being = Being {
        kind: 1038,
        position: squirrel,
    };
    world.beings.insert(SQUIRREL, being);
    world
}

fn hunt() -> (Squirrels, Instant) {
    let now = Instant::now();
    (Squirrels::new(now, Duration::from_secs(600)), now)
}

fn seconds(seconds: f32) -> Duration {
    Duration::from_secs_f32(seconds)
}

#[test]
fn packets_are_the_ones_of_the_recorded_hunt() {
    assert_eq!(Action::Walk(FAR).packet(), [0x85, 0, 0x0d, 0xc4, 0x10]);
    assert_eq!(
        Action::Attack(SQUIRREL).packet(),
        [0x89, 0, 0xc7, 0x7f, 0x8e, 0x06, 7]
    );
    assert_eq!(Action::PickUp(3).packet(), [0x9f, 0, 3, 0, 0, 0]);
}

#[test]
fn walks_to_the_squirrel_and_attacks_on_arrival() {
    let (mut hunt, now) = hunt();
    let mut world = world(FAR);
    assert_eq!(hunt.next(&world, now), Ok(Some(Action::Walk(FAR))));
    world.player.destination = Some(FAR);
    // 5 steps of 210 ms, and the gap.
    assert_eq!(hunt.next(&world, now + seconds(1.5)), Ok(None));
    assert_eq!(
        hunt.next(&world, now + seconds(1.6)),
        Ok(Some(Action::Attack(SQUIRREL)))
    );
}

#[test]
fn lets_the_attack_go_on_while_the_blows_land() {
    let (mut hunt, now) = hunt();
    let mut world = world(HERE);
    assert_eq!(hunt.next(&world, now), Ok(Some(Action::Attack(SQUIRREL))));
    for second in 1..20_u16 {
        world.player.blows += 1;
        let later = now + seconds(f32::from(second));
        assert_eq!(hunt.next(&world, later), Ok(None));
    }
}

#[test]
fn picks_up_the_items_first() {
    let (mut hunt, now) = hunt();
    let mut world = world(HERE);
    let item = FloorItem {
        item: 807,
        amount: 1,
        position: HERE,
    };
    world.items.insert(3, item);
    assert_eq!(hunt.next(&world, now), Ok(Some(Action::PickUp(3))));
    world.items.clear();
    assert_eq!(hunt.next(&world, now + seconds(0.4)), Ok(None));
    assert_eq!(
        hunt.next(&world, now + seconds(0.5)),
        Ok(Some(Action::Attack(SQUIRREL)))
    );
}

#[test]
fn walks_again_without_a_blow_and_then_leaves_the_squirrel() {
    let (mut hunt, now) = hunt();
    let world = world(HERE);
    let actions: Vec<Action> = (0..200_u16)
        .filter_map(|tick| {
            hunt.next(&world, now + seconds(f32::from(tick) / 10.0))
                .expect("the hunt goes on")
        })
        .collect();
    let (attack, walk) = (Action::Attack(SQUIRREL), Action::Walk(HERE));
    assert_eq!(actions, [attack, walk, attack, walk, attack, walk]);
    assert_eq!(hunt.next(&world, now + seconds(50.0)), Ok(Some(attack)));
}

#[test]
fn rests_with_low_hp() {
    let (mut hunt, now) = hunt();
    let mut world = world(HERE);
    world.player.hp = Some(269);
    assert_eq!(hunt.next(&world, now), Ok(Some(Action::Sit)));
    world.player.hp = Some(600);
    assert_eq!(hunt.next(&world, now + seconds(1.0)), Ok(None));
    world.player.hp = Some(630);
    assert_eq!(
        hunt.next(&world, now + seconds(2.0)),
        Ok(Some(Action::Stand))
    );
}

#[test]
fn stops_when_the_character_dies_or_the_time_is_up() {
    let (mut hunt, now) = hunt();
    let mut world = world(HERE);
    assert_eq!(hunt.next(&world, now + seconds(600.0)), Err(Stop::TimeUp));
    world.player.hp = Some(0);
    assert_eq!(hunt.next(&world, now), Err(Stop::Dead));
}
