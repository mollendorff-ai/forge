//! forge-e2e-r: validates forge analytics against R. The command line is
//! `forge_e2e_r::cli`.

use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::from(forge_e2e_r::cli::main_with(
        std::env::args_os(),
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    ))
}
