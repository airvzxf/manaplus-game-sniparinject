//! The routes around the walls of a map, and the hunt that takes them.

use std::time::{Duration, Instant};

use manaplus_game_sniparinject::{Action, Being, Point, Squirrels, Walls, World};

/// A map of 40x20 with a wall at x = 20, open only in its last row.
fn walls(open: bool) -> Walls {
    let mut bytes = vec![40, 0, 20, 0];
    for y in 0..20 {
        bytes.extend((0..40).map(|x| u8::from(x == 20 && !(open && y == 19))));
    }
    Walls::parse(&bytes).expect("a map")
}

const HERE: Point = Point { x: 18, y: 5 };
const BEHIND: Point = Point { x: 22, y: 5 };

fn world() -> World {
    let mut world = World::default();
    world.player.position = Some(HERE);
    world.player.hp = Some(900);
    world.player.max_hp = Some(900);
    world
}

/// Follow the walks of a hunt, as a server that accepts them all.
fn walks(hunt: &mut Squirrels, world: &mut World, now: Instant, seconds: u32) -> Vec<Action> {
    let mut actions = Vec::new();
    for tick in 0..seconds * 10 {
        let now = now + Duration::from_millis(100) * tick;
        if let Some(action) = hunt.next(world, now).expect("the hunt goes on") {
            if let Action::Walk(to) = action {
                world.player.position = world.player.place();
                world.player.destination = Some(to);
            }
            actions.push(action);
        }
    }
    actions
}

#[test]
fn a_file_that_is_not_a_map_is_an_error() {
    assert!(Walls::parse(&[40, 0, 20, 0, 1]).is_none());
    assert!(Walls::parse(&[0; 4]).is_none());
}

#[test]
fn a_warp_loads_the_map_from_the_same_folder() {
    let folder = std::env::temp_dir().join(format!("walls-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join("014-1.wlk"), [1, 0, 1, 0, 0]).expect("a file");
    let first = folder.join("011-1.wlk");
    let next = Walls::load_beside(&first, "014-1.gat");
    let missing = Walls::load_beside(&first, "015-1.gat");
    let nameless = Walls::load_beside(&first, "..");
    std::fs::remove_dir_all(&folder).expect("the folder is there");

    let next = next.expect("the map");
    assert!(next.routes(Point { x: 0, y: 0 }).is_some());
    let error = missing.expect_err("no file");
    assert!(error.contains("015-1.wlk"), "{error}");
    assert!(nameless.is_err());
}

#[test]
fn the_route_goes_around_the_wall() {
    let walls = walls(true);
    let routes = walls.routes(HERE).expect("a free tile");
    // 14 rows down, through the gap, and 14 rows up.
    let steps = routes.distance(BEHIND).expect("a route");
    assert!((28..34).contains(&steps), "{steps} steps");
    assert_eq!(routes.leg(BEHIND, 100), Some(BEHIND));
    let leg = routes.leg(BEHIND, 12).expect("a leg");
    assert_eq!(leg.y, 17);
    assert!(walls.routes(Point { x: 20, y: 5 }).is_none());
    assert!(walls.routes(Point { x: 99, y: 5 }).is_none());
}

#[test]
fn hunts_a_squirrel_behind_a_wall_by_legs() {
    let now = Instant::now();
    let mut hunt = Squirrels::new(now, Duration::from_secs(600));
    hunt.enter(Some(walls(true)));
    let mut world = world();
    let squirrel = Being {
        kind: 1038,
        position: BEHIND,
        destination: BEHIND,
        speed: 800,
        since: now,
    };
    world.beings.insert(7, squirrel);
    let actions = walks(&mut hunt, &mut world, now, 8);
    assert_eq!(actions[2..4], [Action::Walk(BEHIND), Action::Attack(7)]);

    // Without a gap there is no way, so it does not even try.
    let mut hunt = Squirrels::new(now, Duration::from_secs(600));
    hunt.enter(Some(walls(false)));
    world.player.position = Some(HERE);
    world.player.destination = None;
    assert_eq!(hunt.next(&world, now), Ok(None));
}

#[test]
fn explores_the_map_without_squirrels() {
    let now = Instant::now();
    let mut hunt = Squirrels::new(now, Duration::from_secs(600));
    hunt.enter(Some(walls(true)));
    let mut world = world();
    let actions = walks(&mut hunt, &mut world, now, 60);
    assert!(actions.len() > 3, "{actions:?}");
    assert!(actions.iter().all(|it| matches!(it, Action::Walk(_))));
}
