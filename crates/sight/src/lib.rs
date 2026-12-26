//! Lets a brain see and use the windows of this computer. It is a tool server that speaks MCP over
//! its standard input and output, so every kind of brain can take it along.

#[cfg(windows)]
mod desk;
#[cfg(any(not(windows), test))]
mod relay;
mod server;
mod tools;

use std::io;

/// Serves the windows of this desktop until the brain hangs up.
#[cfg(windows)]
pub fn serve() -> io::Result<()> {
    server::run(&mut desk::Desktop::new()?, io::stdin().lock(), io::stdout())
}

/// Serves the window the person shares in KnightSight until the brain hangs up. `start` starts
/// KnightSight when it is not there yet.
#[cfg(not(windows))]
pub fn serve(start: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    let address = ([127, 0, 0, 1], 47613).into();
    server::run(&mut relay::Relay { address, start }, io::stdin().lock(), io::stdout())
}
