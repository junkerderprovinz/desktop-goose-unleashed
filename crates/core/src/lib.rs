//! The goose herself: where she is, what she is up to and what she looks like.
//!
//! Nothing in here reads a clock, a file or the network. The shell around it, a window on the desktop
//! or a page in the browser, feeds [`Input`] in, calls [`Goose::step`] for every frame, carries out the
//! [`Effect`]s and lends a [`Canvas`] to draw on.
//!
//! Without a helper in the settings nobody is on the screen, and it is up to the shell to ask for one.

mod art;
mod bubble;
mod canvas;
mod demo;
mod figure;
mod goose;
mod habits;
mod ideas;
mod mind;
mod motion;
mod news;
mod pranks;
mod puppet;
mod raccoon;
mod reminders;
mod script;
mod settings;
mod shell;
mod sound;
mod stage;
mod tasks;
mod words;
mod world;

pub use canvas::{Align, Block, Canvas, Face, Font, Group, Ink, Picture, Tint, Typesetter};
pub use goose::{Goose, Start};
pub use kurbo;
pub use peniko;
pub use raccoon::PARTS as RACCOON_PARTS;
pub use settings::{Helper, Settings};
pub use shell::*;
