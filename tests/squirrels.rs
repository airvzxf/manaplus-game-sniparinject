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
    world.beings.insert(SQUIRREL, still(squirrel));
    world
}

/// A squirrel that does not walk.
fn still(position: Point) -> Being {
    Being {
        kind: 1038,
        position,
        destination: position,
        speed: 800,
        since: Instant::now(),
    }
}

/// An item at the feet of the character.
fn item(since: Instant) -> FloorItem {
    FloorItem {
        item: 807,
        amount: 1,
        position: HERE,
        since,
    }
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
    // 3 diagonal steps of 210 ms, 2 straight ones of 150 ms, and the lag.
    assert_eq!(hunt.next(&world, now + seconds(1.0)), Ok(None));
    assert_eq!(
        hunt.next(&world, now + seconds(1.1)),
        Ok(Some(Action::Attack(SQUIRREL)))
    );
}

#[test]
fn goes_where_a_walking_squirrel_is() {
    let (mut hunt, now) = hunt();
    let mut world = world(HERE);
    let squirrel = Being {
        position: Point { x: 60, y: 70 },
        destination: HERE,
        since: now,
        ..still(HERE)
    };
    world.beings.insert(SQUIRREL, squirrel);
    // It took 3 of its 8 steps of 800 ms.
    let place = Point { x: 60, y: 67 };
    assert_eq!(
        hunt.next(&world, now + seconds(2.5)),
        Ok(Some(Action::Walk(place)))
    );
    world.player.destination = Some(place);
    // It comes closer during the walk.
    assert_eq!(
        hunt.next(&world, now + seconds(3.4)),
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
    world.items.insert(3, item(now));
    assert_eq!(hunt.next(&world, now), Ok(Some(Action::PickUp(3))));
    world.items.clear();
    assert_eq!(hunt.next(&world, now + seconds(0.4)), Ok(None));
    assert_eq!(
        hunt.next(&world, now + seconds(0.5)),
        Ok(Some(Action::Attack(SQUIRREL)))
    );
}

#[test]
fn picks_up_the_next_item_with_the_same_id() {
    let (mut hunt, now) = hunt();
    let mut world = world(HERE);
    world.items.insert(3, item(now));
    assert_eq!(hunt.next(&world, now), Ok(Some(Action::PickUp(3))));
    world.items.insert(3, item(now + seconds(0.1)));
    assert_eq!(
        hunt.next(&world, now + seconds(0.5)),
        Ok(Some(Action::PickUp(3)))
    );
}

#[test]
fn walks_to_an_item_soon_after_a_pick_up_without_effect() {
    let (mut hunt, now) = hunt();
    let mut world = world(FAR);
    world.items.insert(3, item(now));
    assert_eq!(hunt.next(&world, now), Ok(Some(Action::PickUp(3))));
    assert_eq!(hunt.next(&world, now + seconds(0.5)), Ok(None));
    assert_eq!(
        hunt.next(&world, now + seconds(0.6)),
        Ok(Some(Action::Walk(HERE)))
    );
}

#[test]
fn goes_back_to_an_old_place_without_squirrels_in_sight() {
    let (mut hunt, now) = hunt();
    let mut world = world(HERE);
    assert_eq!(hunt.next(&world, now), Ok(Some(Action::Attack(SQUIRREL))));
    world.beings.clear();
    // The squirrel died here, and the character is now far from there.
    assert_eq!(hunt.next(&world, now + seconds(1.0)), Ok(None));
    world.player.position = Some(Point { x: 80, y: 62 });
    let mut later = now + seconds(1.0);
    let action = loop {
        later += seconds(0.1);
        if let Some(action) = hunt.next(&world, later).expect("the hunt goes on") {
            break action;
        }
    };
    assert_eq!(action, Action::Walk(HERE));
    let pause = later - now;
    assert!(
        (seconds(3.0)..seconds(6.2)).contains(&pause),
        "it waited {pause:?}"
    );

    // A squirrel comes in sight on the way: the character is not at the end of
    // its walk yet.
    world.player.destination = Some(HERE);
    world.beings.insert(SQUIRREL + 1, still(HERE));
    assert_eq!(
        hunt.next(&world, later + seconds(0.5)),
        Ok(Some(Action::Walk(HERE)))
    );
}

#[test]
fn waits_for_the_items_of_a_dead_squirrel() {
    let (mut hunt, now) = hunt();
    let mut world = world(HERE);
    assert_eq!(hunt.next(&world, now), Ok(Some(Action::Attack(SQUIRREL))));
    world.beings.clear();
    world.beings.insert(SQUIRREL + 1, still(FAR));
    assert_eq!(hunt.next(&world, now + seconds(1.0)), Ok(None));
    let mut other = world.clone();
    other.items.insert(3, item(now));
    assert_eq!(
        hunt.next(&other, now + seconds(1.5)),
        Ok(Some(Action::PickUp(3)))
    );
    // Nothing else falls.
    assert_eq!(
        hunt.next(&world, now + seconds(2.0)),
        Ok(Some(Action::Walk(FAR)))
    );
}

#[test]
fn walks_again_without_a_blow_and_then_leaves_the_squirrel() {
    let (mut hunt, now) = hunt();
    let mut world = world(HERE);
    world.player.destination = Some(HERE);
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
fn leaves_a_squirrel_behind_a_wall_and_goes_elsewhere() {
    let (mut hunt, now) = hunt();
    let mut world = world(HERE);
    world.beings.clear();
    assert_eq!(hunt.next(&world, now), Ok(None));
    // The server does not answer the walks to the squirrel.
    let corner = Point { x: 80, y: 62 };
    let squirrel = Point { x: 80, y: 70 };
    world.player.position = Some(corner);
    world.beings.insert(SQUIRREL, still(squirrel));
    let actions: Vec<Action> = (0..100_u16)
        .filter_map(|tick| {
            hunt.next(&world, now + seconds(f32::from(tick) / 10.0))
                .expect("the hunt goes on")
        })
        .collect();
    let walk = Action::Walk(squirrel);
    assert_eq!(actions[..3], [walk, walk, Action::Walk(HERE)]);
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
