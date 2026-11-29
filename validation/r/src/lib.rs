//! forge-e2e-r: E2E validation of forge analytics against R.
//!
//! Validates statistical and analytics functions by comparing forge output
//! against R validators at runtime.

pub mod analytics;
pub mod cli;
pub mod cli_runner;
pub mod monte_carlo;
pub mod r_validator;
pub mod sampling;
pub mod stats;
pub mod types;
pub mod value_of_information;

/// What the tests of the runners share: stand-ins for Forge and Rscript.
#[cfg(test)]
pub(crate) mod testing {
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::sync::{LockResult, Mutex, MutexGuard};

    static SERIAL: Mutex<()> = Mutex::new(());

    /// A test that writes a stand-in program and runs it, or runs any
    /// process, holds this while it does. A process another thread starts
    /// while a program is open for writing keeps it open until it execs, and
    /// running the program then fails with "text file busy".
    pub fn serial() -> LockResult<MutexGuard<'static, ()>> {
        SERIAL.lock()
    }

    /// Writes the shell script `body` as the executable `name` in `dir`.
    pub fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }
}
