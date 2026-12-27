//! Installing what was chosen, one program after the other: download, check, run its own setup, and see that it did.

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::products::{PRODUCTS, Product, Quiet};
use crate::release::{self, Release};

/// A Windows process creation flag: no console window.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// One program to install.
pub struct Job {
    /// Its place in `PRODUCTS`.
    pub index: usize,
    /// None when it was not found before: it is looked for again.
    pub release: Option<Release>,
    /// Look for its newest preview instead of its newest release.
    pub preview: bool,
    pub sign_in: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    Waiting,
    Downloading,
    Installing,
    Done,
    Failed(String),
}

/// Does `jobs` in turn, telling `news` each step. One that fails does not keep the others from being installed.
pub fn run(jobs: Vec<Job>, news: impl Fn(usize, Stage)) {
    for job in jobs {
        let index = job.index;
        let done = install(job, |stage| news(index, stage));
        news(index, done.map_or_else(Stage::Failed, |()| Stage::Done));
    }
}

fn install(job: Job, stage: impl Fn(Stage)) -> Result<(), String> {
    let product = &PRODUCTS[job.index];
    stage(Stage::Downloading);
    let release = job.release.map_or_else(|| release::find(product, job.preview), Ok)?;
    let program = release.download()?;
    stage(Stage::Installing);
    let folder = std::env::temp_dir().join(format!("mochi-suite-{}", std::process::id()));
    let setup = folder.join(product.setup);
    let saved = fs::create_dir_all(&folder).and_then(|()| fs::write(&setup, &program));
    let ran = saved.map_err(|e| format!("The setup cannot be saved: {e}")).and_then(|()| set_up(product, &setup));
    // What cannot be removed is for Windows to clean up.
    let _ = fs::remove_dir_all(&folder);
    ran?;
    // Each setup puts itself in place as the program, so this says for certain whether it did.
    if !fs::read(product.exe()?).is_ok_and(|installed| release.is(&installed)) {
        return Err("Its setup ended without installing it".into());
    }
    product.set_start_at_sign_in(job.sign_in)
}

/// Runs a setup to its end.
fn set_up(product: &Product, setup: &Path) -> Result<(), String> {
    let failed = |e| format!("Its setup cannot be started: {e}");
    let mut command = Command::new(setup);
    command.arg("install").creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null());
    match product.quiet {
        // Not its output: the program it starts would hold that open for as long as it runs.
        Quiet::Window => {
            command.arg("--update").stdout(Stdio::null()).stderr(Stdio::null()).status().map_err(failed)?;
            Ok(())
        }
        Quiet::Console => {
            let output = command.output().map_err(failed)?;
            if output.status.success() {
                return Ok(());
            }
            let said = String::from_utf8_lossy(&output.stderr);
            Err(match said.trim() {
                "" => "Its setup failed without a reason".into(),
                said => said.split_once(": ").map_or(said, |(_, reason)| reason).into(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// In the real places, which nobody's own account should be used for.
    #[test]
    #[ignore = "installs all three programs for this user"]
    fn installs_for_real() {
        // Not `CI`, which some terminals and tools set as well.
        let meant = std::env::var("MOCHI_SUITE_INSTALL_FOR_REAL").is_ok_and(|value| value == "yes");
        assert!(meant, "only for a PC that is thrown away afterwards");
        let job = |index| Job { index, release: None, preview: false, sign_in: true };
        let jobs = (0..PRODUCTS.len()).map(job).collect();
        let ends = RefCell::new(Vec::new());
        run(jobs, |index, stage| {
            println!("{}: {stage:?}", PRODUCTS[index].name);
            if matches!(stage, Stage::Done | Stage::Failed(_)) {
                ends.borrow_mut().push(stage);
            }
        });
        assert_eq!(ends.into_inner(), [Stage::Done, Stage::Done, Stage::Done]);
        for product in &PRODUCTS {
            assert!(product.installed().is_some(), "{} is in Windows' list of apps", product.name);
            assert_eq!(product.starts_at_sign_in(), product.can_start_at_sign_in(), "{}", product.name);
        }
    }
}
