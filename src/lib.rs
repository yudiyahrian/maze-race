//! Maze Race: three search algorithms run through the same maze, one tile at a time.
//!
//! * [`grid`] is the maze itself.
//! * [`search`] is A*, Dijkstra and BFS, written as one search with two small differences.
//! * [`race`] runs the three side by side and decides who won.
//! * [`generate`] makes new mazes.
//! * [`app`] is everything you see.
//!
//! The first four know nothing about the screen, so they are tested on their own.

pub mod app;
mod board;
pub mod generate;
pub mod grid;
pub mod race;
pub mod rng;
pub mod search;
mod theme;
