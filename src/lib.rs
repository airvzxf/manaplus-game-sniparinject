//! Follow the state of a `ManaPlus` game from the packets that
//! [`sniparinject`] reads with the protocol of `src/settings.yml`.

pub mod world;

pub use world::{Being, FloorItem, Player, Point, World};
