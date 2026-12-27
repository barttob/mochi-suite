//! The programs of the suite: where each one's releases are, how its setup runs without questions, and what this PC has
//! of it already.

use std::path::PathBuf;
use std::time::Duration;

use mochi_windows::{process, registry};

const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// How the newest release says what its setup program has to be.
pub enum Proof {
    /// A manifest with a signature beside it (`.sig`), by the key whose public half (X then Y) is given in hex.
    Signed { manifest: &'static str, key: &'static str },
    /// A list of SHA-256 sums, which only the connection to GitHub vouches for.
    Sums(&'static str),
}

/// How a setup installs without asking.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Quiet {
    /// `install --update`: a small window that closes by itself and starts the program. It shows what went wrong, and
    /// its exit code does not say.
    Window,
    /// `install`: no window; what went wrong is on its error output.
    Console,
}

pub struct Product {
    pub name: &'static str,
    pub about: &'static str,
    /// Names its program folder, its entry in Windows' list of apps and its start at sign-in.
    id: &'static str,
    exe: &'static str,
    pub repo: &'static str,
    pub setup: &'static str,
    pub proof: Proof,
    /// Whether its previews can be chosen, with Ctrl+Shift+P.
    pub previews: bool,
    pub quiet: Quiet,
    /// What follows the program in its start at sign-in, for one that can.
    sign_in: Option<&'static str>,
}

/// In the order they are installed.
pub static PRODUCTS: [Product; 3] = [
    Product {
        name: "Mochi Shell",
        about: "Bar, launcher, Start menu and Alt+Tab, instead of the taskbar",
        id: "MochiShell",
        exe: "mochi.exe",
        repo: "barttob/mochi",
        setup: "MochiShellSetup.exe",
        // tools/fresh/update.rs, PUBLIC_KEY.
        proof: Proof::Signed {
            manifest: "mochi-update.txt",
            key: "baef6f071479cd8a6b33a9cdc5152a14817d993839106839db109ef96299f347\
                  ba41187689264262d8e9c43398a10b9d1877c18fbbe8524562535a81185f117f",
        },
        previews: true,
        quiet: Quiet::Window,
        sign_in: Some(""),
    },
    Product {
        name: "Mochi Files",
        about: "A quick, calm file explorer; Windows' own stays",
        id: "MochiFiles",
        exe: "mochi-files.exe",
        repo: "barttob/mochi-files",
        setup: "MochiFilesSetup.exe",
        // fresh/update-key.txt.
        proof: Proof::Signed {
            manifest: "mochi-files-update.txt",
            key: "18b50fcf11ed95e7dfdb5e87911fed53ec974dbc93d90c56946716d8a0b4b100\
                  fe87a5a163986ce77d2df9977f4e192da4f98cd2fd7665d78bb426bfd17c8d81",
        },
        previews: false,
        quiet: Quiet::Window,
        sign_in: None,
    },
    Product {
        name: "Mochi Tiles",
        about: "Gives every window its place, with workspaces and shortcuts",
        id: "MochiTiles",
        exe: "mochi-tiles.exe",
        repo: "barttob/mochi-tiles",
        setup: "MochiTilesSetup.exe",
        proof: Proof::Sums("SHA256SUMS.txt"),
        previews: false,
        quiet: Quiet::Console,
        sign_in: Some(" start"),
    },
];

impl Product {
    /// The installed program, whether it is there or not.
    pub fn exe(&self) -> Result<PathBuf, String> {
        let local = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set")?;
        Ok(PathBuf::from(local).join("Programs").join(self.id).join(self.exe))
    }

    /// The version this PC has.
    pub fn installed(&self) -> Option<String> {
        self.exe().ok().filter(|exe| exe.is_file())?;
        registry::get_string(&format!(r"{UNINSTALL_KEY}\{}", self.id), "DisplayVersion")
    }

    pub fn is_running(&self) -> bool {
        self.exe().is_ok_and(|exe| !process::wait_for_exit_of(&exe, Duration::ZERO))
    }

    pub fn can_start_at_sign_in(&self) -> bool {
        self.sign_in.is_some()
    }

    pub fn starts_at_sign_in(&self) -> bool {
        registry::get_string(RUN_KEY, self.id).is_some()
    }

    /// Writes what the program itself would: its own settings and uninstaller find it there.
    pub fn set_start_at_sign_in(&self, on: bool) -> Result<(), String> {
        let Some(arguments) = self.sign_in else { return Ok(()) };
        let done = if on {
            registry::set_string(RUN_KEY, self.id, &format!("\"{}\"{arguments}", self.exe()?.display()))
        } else {
            registry::delete_value(RUN_KEY, self.id)
        };
        done.map_err(|e| format!("It is installed, but its start at sign-in could not be changed: {e}"))
    }
}
