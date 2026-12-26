#![windows_subsystem = "windows"]
//! Portable entry point. Only the player, its drawing helpers and the text codec for playlists and subtitles.
use winrust_common::style as theme;

mod gui;
#[path = "../../photoview/src/frame.rs"]
mod frame;
mod draw;
#[allow(dead_code)]
#[path = "../../wintools/src/notepad/codec.rs"]
mod notepad;
mod player;

fn main() {
    player::run(std::env::args_os().nth(1).map(Into::into));
}
