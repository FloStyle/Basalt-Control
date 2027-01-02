#![windows_subsystem = "windows"]
#![allow(non_snake_case)]
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    thread,
};
mod adapters;
mod advanced;
mod app;
mod export_config;
mod harness;
mod metrics;
mod network;
mod process;
mod settings;
mod upstream;
mod upstream_ui;
use app::*;
mod desktop;
mod fields;
mod localize;
mod monitor;
mod raster;
mod window;

fn main() {
    if env::args_os()
        .nth(1)
        .is_some_and(|x| x == "--export-config")
    {
        let Some(p) = env::args_os().nth(2) else {
            std::process::exit(2)
        };
        if export_config::cli(Path::new(&p)).is_err() {
            std::process::exit(1)
        }
        return;
    }
    let check = env::args_os().nth(1).is_some_and(|x| x == "--self-test");
    if let Err(e) = run(check) {
        if check {
            std::process::exit(2)
        }
        let msg = format!(
            "Basalt Control — {}\0",
            localize::error(&format!("{e:#}"), english())
        )
        .encode_utf16()
        .collect::<Vec<_>>();
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                std::ptr::null_mut(),
                msg.as_ptr(),
                std::ptr::null(),
                16,
            );
        }
    }
}
fn run(check: bool) -> Result<()> {
    env::var_os("LOCALAPPDATA")
        .filter(|p| !p.is_empty())
        .context("Windows local data folder unavailable")?;
    settings::initialize()?;
    if check {
        return desktop::smoke();
    }
    window::run()
}
