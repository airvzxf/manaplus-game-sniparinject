//! What the player can see: where the character is, and the beings and the
//! items around it.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use sniparinject::packet::{Content, Event, Packet};
use sniparinject::proxy::Seen;
use sniparinject::value::Value;

/// A tile of the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: u16,
    pub y: u16,
}

impl Point {
    /// The steps between two tiles on an open map: a diagonal step is one.
    #[must_use]
    pub fn distance(self, other: Self) -> u16 {
        self.x.abs_diff(other.x).max(self.y.abs_diff(other.y))
    }

    /// The time that a walk to another tile takes on an open map, with the
    /// milliseconds of a straight step. A diagonal one takes 1.4 times as long.
    #[must_use]
    pub fn walk_time(self, to: Self, speed: u16) -> Duration {
        let (x, y) = (self.x.abs_diff(to.x), self.y.abs_diff(to.y));
        let (diagonal, straight) = (x.min(y), x.abs_diff(y));
        let tenths = u64::from(diagonal) * 14 + u64::from(straight) * 10;
        Duration::from_millis(tenths * u64::from(speed) / 10)
    }

    /// The next tile of a walk: the diagonal steps go first.
    fn step(self, to: Self) -> Self {
        let next = |from: u16, to: u16| match from.cmp(&to) {
            Ordering::Less => from + 1,
            Ordering::Equal => from,
            Ordering::Greater => from - 1,
        };
        Self {
            x: next(self.x, to.x),
            y: next(self.y, to.y),
        }
    }

    /// Read the 3 bytes of a position: 10 bits for each axis, then 4 bits
    /// for the direction.
    fn unpack(bytes: &[u8]) -> Option<Self> {
        let &[a, b, c] = bytes.first_chunk::<3>()?;
        let [a, b, c] = [a, b, c].map(u16::from);
        Some(Self {
            x: a << 2 | b >> 6,
            y: (b & 0x3f) << 4 | c >> 4,
        })
    }

    /// Read the 5 bytes of a walk: 10 bits for each axis of both ends.
    fn unpack_walk(bytes: &[u8]) -> Option<(Self, Self)> {
        let from = Self::unpack(bytes)?;
        let &[_, _, c, d, e] = bytes.first_chunk::<5>()?;
        let [c, d, e] = [c, d, e].map(u16::from);
        let to = Self {
            x: (c & 0xf) << 6 | d >> 2,
            y: (d & 3) << 8 | e,
        };
        Some((from, to))
    }
}

/// The character of the client.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Player {
    /// The id of the account: the server names the character with it.
    pub id: Option<u32>,
    /// The last place where the server said that the character was.
    pub position: Option<Point>,
    /// Where the character walks to. The server does not tell when it
    /// arrives, nor when an attack stops it on the way: the start of the
    /// next walk tells where it really was.
    pub destination: Option<Point>,
    pub hp: Option<i32>,
    pub max_hp: Option<i32>,
    /// The milliseconds that a step takes.
    pub speed: Option<u16>,
    /// The blows of the character on the beings in sight. The server does
    /// not answer an attack out of reach, so this does not change.
    pub blows: u32,
}

impl Player {
    /// Where the character is once its walk ends.
    #[must_use]
    pub fn place(&self) -> Option<Point> {
        self.destination.or(self.position)
    }
}

/// A monster, an NPC or another player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Being {
    /// The kind of monster or NPC, such as 1038 for a squirrel.
    pub kind: u16,
    /// Where it was when the server told its position.
    pub position: Point,
    /// Where it walks to, or the same place.
    pub destination: Point,
    /// The milliseconds that a step takes.
    pub speed: u16,
    /// When the server told its position.
    pub since: Instant,
}

impl Being {
    /// Where it is now, on its way to its destination.
    #[must_use]
    pub fn place(&self, now: Instant) -> Point {
        let mut left = now.saturating_duration_since(self.since);
        let mut place = self.position;
        while place != self.destination {
            let next = place.step(self.destination);
            match left.checked_sub(place.walk_time(next, self.speed)) {
                Some(rest) => left = rest,
                None => break,
            }
            place = next;
        }
        place
    }
}

/// An item on the floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloorItem {
    pub item: u16,
    pub amount: u16,
    pub position: Point,
    /// When it came in sight. The server gives the object id of an item that
    /// is gone to the next one that falls.
    pub since: Instant,
}

/// The state of the game around the character.
#[derive(Clone, Debug, Default)]
pub struct World {
    pub player: Player,
    /// The map where the last warp led, such as `011-1.gat`. The map server
    /// does not tell the one where the character enters the game, but the
    /// character server does: only [`Client`](crate::Client) knows it.
    pub map: Option<String>,
    /// The beings in sight, by id.
    pub beings: BTreeMap<u32, Being>,
    /// The items in sight, by object id.
    pub items: BTreeMap<u32, FloorItem>,
}

impl World {
    /// Update the state with an event of the proxy. What the server said
    /// counts, even when a filter hides it from the client, and the packets
    /// injected to the client do not.
    pub fn on_event(&mut self, event: &Event, seen: &Seen) {
        if let Event::Packet(packet) = event
            && !(seen.injected && packet.from_host)
        {
            self.apply(packet);
        }
    }

    /// Update the state with a packet. A packet without the expected fields
    /// changes nothing.
    pub fn apply(&mut self, packet: &Packet) {
        let _ = if packet.from_host {
            self.apply_host(packet)
        } else {
            self.apply_node(packet)
        };
    }

    fn apply_node(&mut self, packet: &Packet) -> Option<()> {
        if packet.id == 0x72 {
            let id = number(packet, "Account ID")?;
            // A warp to the map of another server comes before this.
            let map = self.map.take();
            *self = Self {
                map,
                ..Self::default()
            };
            self.player.id = Some(id);
        }
        Some(())
    }

    fn apply_host(&mut self, packet: &Packet) -> Option<()> {
        match packet.id {
            0x73 => {
                let position = Point::unpack(bytes(packet, "Position")?)?;
                self.enter(position);
            }
            0x91 | 0x92 => {
                let position = point(packet)?;
                self.map = Some(text(packet, "Map")?);
                self.enter(position);
            }
            0x87 => {
                let (from, to) = Point::unpack_walk(bytes(packet, "XY,XY")?)?;
                self.player.position = Some(from);
                self.player.destination = Some(to);
            }
            0x88 => {
                let id = number(packet, "ID")?;
                let position = point(packet)?;
                if self.player.id == Some(id) {
                    self.player.position = Some(position);
                    self.player.destination = None;
                } else if let Some(being) = self.beings.get_mut(&id) {
                    being.position = position;
                    being.destination = position;
                    being.since = Instant::now();
                }
            }
            0x78 | 0x7b => {
                // Two other bytes come before the position.
                let place = bytes(packet, "XY,XY")?.get(2..)?;
                let (position, destination) = if packet.id == 0x78 {
                    let position = Point::unpack(place)?;
                    (position, position)
                } else {
                    Point::unpack_walk(place)?
                };
                let being = Being {
                    kind: number(packet, "Type")?,
                    position,
                    destination,
                    speed: number(packet, "Speed")?,
                    since: Instant::now(),
                };
                self.beings.insert(number(packet, "ID")?, being);
            }
            0x80 => {
                self.beings.remove(&number(packet, "ID")?);
            }
            0x8a => {
                let attacker = number(packet, "Attacker")?;
                let target = number(packet, "Target")?;
                if self.player.id == Some(attacker) && self.beings.contains_key(&target) {
                    self.player.blows += 1;
                }
            }
            0x9d | 0x9e => {
                let item = FloorItem {
                    item: number(packet, "Item ID")?,
                    amount: number(packet, "Amount")?,
                    position: point(packet)?,
                    since: Instant::now(),
                };
                self.items.insert(number(packet, "Object")?, item);
            }
            0xa1 => {
                self.items.remove(&number(packet, "Object")?);
            }
            0xb0 => match number::<u16>(packet, "Type")? {
                0 => self.player.speed = Some(number(packet, "Value")?),
                5 => self.player.hp = Some(number(packet, "Value")?),
                6 => self.player.max_hp = Some(number(packet, "Value")?),
                _ => {}
            },
            _ => {}
        }
        Some(())
    }

    /// The character appears on a map: nothing of the last one is in sight.
    fn enter(&mut self, position: Point) {
        self.player.position = Some(position);
        self.player.destination = None;
        self.beings.clear();
        self.items.clear();
    }
}

/// The value that the struct with this name read, before its `output`.
fn raw<'a>(packet: &'a Packet, name: &str) -> Option<&'a Value> {
    let field = packet
        .fields
        .iter()
        .find(|field| field.name.as_deref() == Some(name))?;
    match &field.content {
        Content::Values(items) => items.first().map(|item| &item.raw),
        Content::Repeat(_) => None,
    }
}

fn number<T: TryFrom<i128>>(packet: &Packet, name: &str) -> Option<T> {
    match raw(packet, name)? {
        Value::Int(value) => T::try_from(*value).ok(),
        _ => None,
    }
}

fn bytes<'a>(packet: &'a Packet, name: &str) -> Option<&'a [u8]> {
    match raw(packet, name)? {
        Value::Bytes(value) => Some(value),
        _ => None,
    }
}

/// The text of some bytes, up to the first zero.
fn text(packet: &Packet, name: &str) -> Option<String> {
    let text = bytes(packet, name)?.split(|&byte| byte == 0).next()?;
    Some(String::from_utf8_lossy(text).into_owned())
}

fn point(packet: &Packet) -> Option<Point> {
    Some(Point {
        x: number(packet, "X")?,
        y: number(packet, "Y")?,
    })
}
