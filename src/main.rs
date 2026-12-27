//! MochiSuiteSetup.exe: one window to choose Mochi's programs in, which are then fetched from their own repositories'
//! newest releases and installed by their own setups.

#![windows_subsystem = "windows"]

mod install;
mod products;
mod release;
mod view;
mod window;

use std::process::ExitCode;

fn main() -> ExitCode {
    mochi_windows::system::attach_parent_console();
    match window::run(view::Setup::new()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("mochi-suite: {error}");
            ExitCode::FAILURE
        }
    }
}
