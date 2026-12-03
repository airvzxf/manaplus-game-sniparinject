//! The walls of a map, and the routes around them.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::path::Path;
use std::time::Duration;

use crate::world::Point;

/// The cost of a straight step and of a diagonal one, as the server counts.
const STRAIGHT: u32 = 10;
const DIAGONAL: u32 = 14;

/// The tiles of a map where nobody can walk.
#[derive(Clone, Debug)]
pub struct Walls {
    width: u16,
    height: u16,
    tiles: Vec<u8>,
}

impl Walls {
    /// Read a `.wlk` file of the server.
    ///
    /// # Errors
    ///
    /// The file can not be read, or it is not a map.
    pub fn load(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        Self::parse(&bytes).ok_or_else(|| format!("{} is not a map.", path.display()))
    }

    /// Read the map with this name, such as `011-1.gat`, from the folder of
    /// another one.
    ///
    /// # Errors
    ///
    /// The file can not be read, or it is not a map.
    pub fn load_beside(other: &Path, name: &str) -> Result<Self, String> {
        let file = Path::new(name)
            .file_name()
            .ok_or_else(|| format!("{name:?} is not the name of a map."))?;
        Self::load(&other.with_file_name(file).with_extension("wlk"))
    }

    /// Read the width and the height, then one byte for each tile: its lowest
    /// bit is a wall.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let (&[a, b, c, d], tiles) = bytes.split_first_chunk::<4>()?;
        let (width, height) = (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
        let size = usize::from(width) * usize::from(height);
        (size > 0 && tiles.len() == size).then(|| Self {
            width,
            height,
            tiles: tiles.to_vec(),
        })
    }

    fn index(&self, place: Point) -> usize {
        usize::from(place.y) * usize::from(self.width) + usize::from(place.x)
    }

    fn free(&self, place: Point) -> bool {
        place.x < self.width && place.y < self.height && self.tiles[self.index(place)] & 1 == 0
    }

    /// The tiles one step away. A diagonal step needs the two tiles beside it.
    fn steps(&self, from: Point) -> impl Iterator<Item = (Point, u32)> {
        let around = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (x, y)));
        around.filter_map(move |(x, y)| {
            let to = Point {
                x: from.x.checked_add_signed(x)?,
                y: from.y.checked_add_signed(y)?,
            };
            let beside = [Point { x: to.x, ..from }, Point { y: to.y, ..from }];
            let cost = if x != 0 && y != 0 { DIAGONAL } else { STRAIGHT };
            (to != from && self.free(to) && beside.into_iter().all(|it| self.free(it)))
                .then_some((to, cost))
        })
    }

    /// The best routes from a tile to all the others. There are none from a
    /// wall: the character is on another map.
    #[must_use]
    pub fn routes(&self, from: Point) -> Option<Routes<'_>> {
        if !self.free(from) {
            return None;
        }
        let mut reached = vec![None; self.tiles.len()];
        reached[self.index(from)] = Some((0, from));
        let mut next = BinaryHeap::from([Reverse((0, from.x, from.y))]);
        while let Some(Reverse((cost, x, y))) = next.pop() {
            let place = Point { x, y };
            if reached[self.index(place)].is_some_and(|(best, _)| best < cost) {
                continue;
            }
            for (to, step) in self.steps(place) {
                let cost = cost + step;
                let best = &mut reached[self.index(to)];
                if best.is_none_or(|(best, _)| cost < best) {
                    *best = Some((cost, place));
                    next.push(Reverse((cost, to.x, to.y)));
                }
            }
        }
        Some(Routes {
            walls: self,
            reached,
        })
    }
}

/// The best routes from a tile.
#[derive(Debug)]
pub struct Routes<'a> {
    walls: &'a Walls,
    /// The cost of each tile, and the tile before it.
    reached: Vec<Option<(u32, Point)>>,
}

impl Routes<'_> {
    fn get(&self, to: Point) -> Option<(u32, Point)> {
        if !self.walls.free(to) {
            return None;
        }
        self.reached[self.walls.index(to)]
    }

    /// The length of the route in straight steps, if there is one.
    #[must_use]
    pub fn distance(&self, to: Point) -> Option<u32> {
        Some(self.get(to)?.0 / STRAIGHT)
    }

    /// The time that the route takes, with the milliseconds of a straight step.
    #[must_use]
    pub fn walk_time(&self, to: Point, speed: u16) -> Option<Duration> {
        let cost = u64::from(self.get(to)?.0);
        Some(Duration::from_millis(
            cost * u64::from(speed) / u64::from(STRAIGHT),
        ))
    }

    /// The tile where the route is after some steps, or its end.
    #[must_use]
    pub fn leg(&self, to: Point, steps: usize) -> Option<Point> {
        let mut route = vec![to];
        let mut place = to;
        loop {
            let (cost, before) = self.get(place)?;
            if cost == 0 {
                break;
            }
            place = before;
            route.push(place);
        }
        Some(route[route.len().saturating_sub(steps + 1)])
    }

    /// The tiles with a route.
    pub fn places(&self) -> impl Iterator<Item = Point> {
        let width = self.walls.width;
        (0..self.walls.height)
            .flat_map(move |y| (0..width).map(move |x| Point { x, y }))
            .filter(|&place| self.get(place).is_some())
    }
}
