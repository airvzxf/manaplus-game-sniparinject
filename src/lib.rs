//! Follow the state of a `ManaPlus` game from the packets that
//! [`sniparinject`] reads with the protocol of `src/settings.yml`.

pub mod squirrels;
pub mod world;

pub use squirrels::{Action, Squirrels, Stop};
pub use world::{Being, FloorItem, Player, Point, World};
