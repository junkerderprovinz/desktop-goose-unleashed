//! Hands tasks to agents and models, asks before they act, and finds what connects to them.
//!
//! [`work`] starts a task and returns a [`Job`] that tells every step. The other functions answer
//! a single question of the settings, and [`grant`] picks one of them by the words of the page.
//! All of them happen on a [`Host`].

mod acp;
mod attachments;
mod calendar;
mod catalog;
mod chat;
mod claude;
mod easel;
mod errand;
mod feed;
mod host;
mod ics;
mod ideas;
mod job;
mod keyfile;
mod mcp;
mod painter;
mod paths;
mod problem;
mod program;
mod registry;
mod rpc;
mod settings;
mod stream;
mod system;
mod toolbox;
mod wish;

#[cfg(test)]
mod tests;

pub use calendar::{Agenda, Entry, Trouble, agenda};
pub use chat::models;
pub use easel::relay;
pub use errand::{greet, knock, work};
pub use feed::{Letter, News, Notice, Source, news, reply};
pub use host::{Host, Secrets};
pub use ics::Appointment;
pub use ideas::{Ideas, ideas};
pub use job::{Action, Event, Job, Outcome, Verdict};
pub use keyfile::KeyFile;
pub use painter::painters;
pub use problem::Problem;
pub use registry::{Found, Needed, Way, search};
pub use settings::{Ask, Brain, Calendar, Feed, Id, Leash, Parcel, Picture, Task, Tool};
pub use wish::grant;

/// Keeps the key of a connection, or forgets it when the value is empty.
pub async fn keep(id: &Id, value: &str, host: &Host) -> Result<(), Problem> {
    host.keep(id.to_string(), value.into()).await
}
