//! forge-e2e-gnumeric: validates Forge against Gnumeric. The command line is
//! `forge_e2e_gnumeric::cli`.

use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::from(forge_e2e_gnumeric::cli::main_with(
        std::env::args_os().collect(),
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    ))
}
