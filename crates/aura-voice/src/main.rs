//! Aura Voice: JBL speakers on a Windows PC.
#![windows_subsystem = "windows"]

mod cards;
mod commands;
mod group;
mod hub;
mod shell;
mod store;
mod system;
mod volume;
mod watch;

fn main() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
    tracing_subscriber::fmt().with_env_filter(filter).init();
    shell::run();
}
