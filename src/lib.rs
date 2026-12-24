//! ortiplex's core, shared by the `ortiplex` CLI and the `ortiplex-gui` app.
//!
//! The GUI links this library too, but only calls the parts that do not
//! download anything: package commands stay in the terminal by construction.

pub mod cheat;
pub mod cli;
pub mod cmd;
pub mod config;
pub mod daemon;
pub mod get;
pub mod gpu;
pub mod hypr;
pub mod notify;
pub mod paths;
pub mod pkg;
pub mod runner;
pub mod snap;
pub mod timefmt;
