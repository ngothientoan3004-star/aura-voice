//! Aura Voice: JBL speakers on a Windows PC.
#![windows_subsystem = "windows"]

mod cards;
mod commands;
mod group;
mod hub;
mod scenes;
mod shell;
mod store;
mod system;
mod volume;
mod watch;

fn main() {
    shell::run();
}
