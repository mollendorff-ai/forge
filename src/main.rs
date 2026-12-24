//! The `forge` program: the command line in `cli::run_from`, on this
//! process's own streams and terminal.

use mollendorff_forge::cli::{self, commands::terminal_width, Console};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().collect();

    // `forge functions | head` must end quietly, like other command-line tools.
    // The servers keep Rust's default, so a client that disconnects is an
    // error on that connection, not the end of the process.
    let server = cli::starts_a_server(&args);
    #[cfg(unix)]
    if !server {
        // SAFETY: restoring the default action for SIGPIPE before any output.
        unsafe {
            libc::signal(libc::SIGPIPE, libc::SIG_DFL);
        }
    }

    // Not locked for the whole run: `forge mcp` serves on the same streams,
    // and a lock held here would block it. Each write locks, as `println!` does.
    // A server reads stdin itself (MCP over stdio), so its console reads
    // nothing; any other command holds stdin's lock, which is buffered
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let (mut none, mut stdin);
    let input: &mut dyn std::io::BufRead = if server {
        none = std::io::empty();
        &mut none
    } else {
        stdin = std::io::stdin().lock();
        &mut stdin
    };
    let mut console = Console::new(&mut out, &mut err, input);
    console.width = terminal_width();
    let colours = |choice| choice == anstream::ColorChoice::Always;
    console.color_out = colours(anstream::AutoStream::choice(&std::io::stdout()));
    console.color_err = colours(anstream::AutoStream::choice(&std::io::stderr()));
    ExitCode::from(cli::run_from(args, &mut console))
}

#[cfg(test)]
mod tests {
    use std::process::ExitCode;

    /// `main` is forge on this process's own arguments: in a test those are
    /// the harness's (the test binary, its filters and flags), which name no
    /// command, so forge refuses them with clap's usage code, 2. And it sets
    /// SIGPIPE back to the default, since that is no server, so that
    /// `forge functions | head` ends quietly
    #[cfg(unix)]
    #[test]
    fn main_runs_forge_on_the_process_arguments_and_ends_quietly_on_a_closed_pipe() {
        // SAFETY: setting and reading back a signal's disposition, in a test
        // binary whose only test this is; the last call restores what Rust
        // sets before main
        let before = unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
        let code = super::main();
        // SAFETY: as above
        let after = unsafe { libc::signal(libc::SIGPIPE, before) };
        assert_eq!(code, ExitCode::from(2));
        assert_eq!(after, libc::SIG_DFL);
    }
}
