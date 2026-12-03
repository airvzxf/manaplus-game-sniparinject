//! Follow the state of a `ManaPlus` game from the packets that
//! [`sniparinject`] reads with the protocol of `src/settings.yml`.

pub mod client;
pub mod squirrels;
pub mod walls;
pub mod world;

pub use client::{Client, Servers};
pub use squirrels::{Action, Squirrels, Stop};
pub use walls::{Routes, Walls};
pub use world::{Being, FloorItem, Player, Point, World};
