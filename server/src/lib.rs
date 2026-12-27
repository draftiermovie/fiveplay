//! The match itself: everything the dedicated server does apart from talking
//! to the network. The game runs it too, for battle royale against bots.
mod bots;
pub mod game;
pub mod guard;
mod horde;
mod objective;
mod royale;
