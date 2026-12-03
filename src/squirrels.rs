//! The recipe that hunts squirrels: walk to the nearest one, attack it, and
//! pick up what it drops.

use std::collections::{BTreeMap, VecDeque};
use std::hash::{BuildHasher, RandomState};
use std::ops::RangeInclusive;
use std::time::{Duration, Instant};

use crate::world::{Player, Point, World};

/// The kind of being of a squirrel.
const SQUIRREL: u16 = 1038;
/// The least time between two actions.
const GAP: Duration = Duration::from_millis(500);
/// How much later than expected a walk can end.
const LAG: Duration = Duration::from_millis(100);
/// How long to wait for the first effect of an attack or a pick up: the server
/// answers at once, or never when the target is out of reach.
const ANSWER: Duration = Duration::from_millis(600);
/// How long to wait for the next blow of an attack.
const PATIENCE: Duration = Duration::from_secs(2);
/// How long after the death of a squirrel its items can still fall: the server
/// drops them half a second later.
const LOOT: Duration = Duration::from_millis(800);
/// The actions without effect on a target before the recipe leaves it.
const TRIES: u32 = 6;
/// The tries that a refused walk adds: two of them are enough. The server does
/// not answer a walk with a long way around a wall.
const REFUSED: u32 = 2;
/// How long the recipe leaves a target alone.
const IGNORE: Duration = Duration::from_secs(30);
/// The milliseconds to stand still with nothing to do, before a walk to look
/// for squirrels.
const PAUSE: RangeInclusive<u64> = 2000..=5000;
/// How far that walk goes: out of what is in sight, but not too far for the
/// server, which refuses the long ones.
const SEARCH: RangeInclusive<u16> = 10..=30;
/// The milliseconds of a step, until the server tells them.
const SPEED: u16 = 150;
/// Rest below this percentage of the HP, until the other one.
const REST_BELOW: i64 = 30;
const REST_UNTIL: i64 = 70;

/// What the character does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Walk(Point),
    /// Attack a being until it dies.
    Attack(u32),
    PickUp(u32),
    /// Sit down, which also ends an attack.
    Sit,
    Stand,
}

impl Action {
    /// The packet that asks the server for the action.
    #[must_use]
    pub fn packet(self) -> Vec<u8> {
        let player_action = |target: u32, action: u8| {
            let mut packet = vec![0x89, 0];
            packet.extend(target.to_le_bytes());
            packet.push(action);
            packet
        };
        match self {
            Self::Walk(Point { x, y }) => {
                let place = (u32::from(x) << 14 | u32::from(y) << 4).to_be_bytes();
                vec![0x85, 0, place[1], place[2], place[3]]
            }
            Self::Attack(target) => player_action(target, 7),
            Self::PickUp(object) => {
                let mut packet = vec![0x9f, 0];
                packet.extend(object.to_le_bytes());
                packet
            }
            Self::Sit => player_action(0, 2),
            Self::Stand => player_action(0, 3),
        }
    }
}

/// Why the hunt ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Dead,
    TimeUp,
}

/// A hunt in progress.
#[derive(Debug)]
pub struct Squirrels {
    end: Instant,
    /// When the next action can go.
    ready: Instant,
    target: Option<Target>,
    /// The actions on the target since the last one with effect.
    tries: u32,
    last: Last,
    /// The squirrel that the character attacked last.
    prey: Option<u32>,
    /// The items of the last squirrel can fall until then.
    loot: Instant,
    /// The blows of the character at the last look.
    blows: u32,
    ignored: BTreeMap<Target, Instant>,
    resting: bool,
    /// Where the hunt began and where squirrels died, the place to go back to first at the front.
    grounds: VecDeque<Point>,
    /// When to look for squirrels, with nothing to do here.
    search: Option<Instant>,
    /// The character may still be on its way to look for squirrels.
    searching: bool,
}

/// What the character goes for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Target {
    Being(u32),
    /// An item, with the time when it came in sight: another one can get its
    /// id.
    Item(u32, Instant),
}

/// The last action on the target, and when it went.
#[derive(Clone, Copy, Debug)]
enum Last {
    None,
    Walk(Instant, Point),
    /// An attack or a pick up, with the time to wait for its effect until.
    Act(Instant),
}

impl Squirrels {
    /// Hunt from `now` until the time is up.
    #[must_use]
    pub fn new(now: Instant, time: Duration) -> Self {
        Self {
            end: now + time,
            ready: now,
            target: None,
            tries: 0,
            last: Last::None,
            prey: None,
            loot: now,
            blows: 0,
            ignored: BTreeMap::new(),
            resting: false,
            grounds: VecDeque::new(),
            search: None,
            searching: false,
        }
    }

    /// The action to do now, if any. Call it again after a moment.
    ///
    /// # Errors
    ///
    /// The hunt ended.
    pub fn next(&mut self, world: &World, now: Instant) -> Result<Option<Action>, Stop> {
        if world.player.hp == Some(0) {
            return Err(Stop::Dead);
        }
        if now >= self.end {
            return Err(Stop::TimeUp);
        }
        if now < self.ready {
            return Ok(None);
        }
        let action = self.choose(world, now);
        if action.is_some() {
            self.ready = now + GAP;
        }
        Ok(action)
    }

    fn choose(&mut self, world: &World, now: Instant) -> Option<Action> {
        let player = &world.player;
        let here = player.place()?;
        let (hp, max_hp) = (i64::from(player.hp?) * 100, i64::from(player.max_hp?));
        if self.resting {
            if hp < max_hp * REST_UNTIL {
                return None;
            }
            self.resting = false;
            return Some(Action::Stand);
        }
        if hp < max_hp * REST_BELOW {
            self.resting = true;
            self.target = None;
            return Some(Action::Sit);
        }

        if player.blows != self.blows {
            self.blows = player.blows;
            if let Last::Act(until) = &mut self.last {
                *until = now + PATIENCE;
                self.tries = 0;
            }
        }
        let in_sight = |target| match target {
            Target::Being(id) => world.beings.contains_key(&id),
            Target::Item(id, since) => world.items.get(&id).is_some_and(|it| it.since == since),
        };
        if self.target.is_some_and(in_sight) && self.waits(player, now) {
            return None;
        }

        if self.prey.is_some_and(|id| !world.beings.contains_key(&id)) {
            self.prey = None;
            self.loot = now + LOOT;
            self.grounds.push_back(here);
        }
        if self.grounds.is_empty() {
            self.grounds.push_back(here);
        }
        self.ignored.retain(|_, until| now < *until);
        let Some((target, place, act)) = self.nearest(world, here, now) else {
            return self.look_elsewhere(player, here, now);
        };
        self.search = None;
        if matches!(act, Action::Attack(_)) && now < self.loot {
            return None;
        }
        if self.target != Some(target) {
            self.target = Some(target);
            self.tries = 0;
            self.last = Last::None;
        }
        if matches!(self.last, Last::Walk(_, to) if player.destination != Some(to)) {
            self.tries += REFUSED;
        }
        if self.tries >= TRIES {
            self.ignored.insert(target, now + IGNORE);
            self.target = None;
            return None;
        }
        self.tries += 1;
        // An action without effect means that the character is not where it
        // seems to be: something stopped it on the way.
        let lost = self.searching || matches!(self.last, Last::Act(_));
        if here.distance(place) > 1 || lost {
            self.searching = false;
            self.last = Last::Walk(now, place);
            Some(Action::Walk(place))
        } else {
            self.last = Last::Act(now + ANSWER);
            if let Action::Attack(squirrel) = act {
                self.prey = Some(squirrel);
            }
            Some(act)
        }
    }

    /// The last action may still have an effect.
    fn waits(&self, player: &Player, now: Instant) -> bool {
        match self.last {
            Last::None => false,
            Last::Act(until) => now < until,
            Last::Walk(when, _) => {
                let walk = match (player.position, player.destination) {
                    (Some(from), Some(to)) => from.walk_time(to, player.speed.unwrap_or(SPEED)),
                    _ => Duration::ZERO,
                };
                now < when + walk + LAG
            }
        }
    }

    /// After a pause, go back to a place where there were squirrels.
    fn look_elsewhere(&mut self, player: &Player, here: Point, now: Instant) -> Option<Action> {
        if now < *self.search.get_or_insert_with(|| now + pause()) {
            return None;
        }
        let away = |place: &Point| SEARCH.contains(&here.distance(*place));
        let place = self.grounds.remove(self.grounds.iter().position(away)?)?;
        self.grounds.push_back(place);
        let walk = here.walk_time(place, player.speed.unwrap_or(SPEED));
        self.search = Some(now + walk + pause());
        self.searching = true;
        Some(Action::Walk(place))
    }

    /// The nearest item, or else the nearest squirrel, and what to do there.
    fn nearest(&self, world: &World, here: Point, now: Instant) -> Option<(Target, Point, Action)> {
        let items = world.items.iter().map(|(&id, item)| {
            let target = Target::Item(id, item.since);
            (target, item.position, Action::PickUp(id))
        });
        let squirrels = world
            .beings
            .iter()
            .filter(|(_, being)| being.kind == SQUIRREL)
            .map(|(&id, being)| (Target::Being(id), being.place(now), Action::Attack(id)));
        let free = |(target, ..): &(Target, Point, Action)| !self.ignored.contains_key(target);
        let distance = |(_, place, _): &(Target, Point, Action)| here.distance(*place);
        items
            .filter(free)
            .min_by_key(distance)
            .or_else(|| squirrels.filter(free).min_by_key(distance))
    }
}

/// How long to stand still this time.
fn pause() -> Duration {
    let (least, most) = PAUSE.into_inner();
    let random = RandomState::new().hash_one(());
    Duration::from_millis(least + random % (most - least + 1))
}
