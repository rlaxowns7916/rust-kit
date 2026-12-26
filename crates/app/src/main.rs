//! Binary entrypoint for the Rust project template.
//!
//! Keep I/O, argument parsing, and process exit codes at the edge; delegate
//! domain logic to `template_core`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let name = std::env::args()
        .nth(1)
        .unwrap_or_else(|| String::from("world"));

    match template_core::greet(&name) {
        Ok(message) => {
            #[expect(
                clippy::print_stdout,
                reason = "CLI entrypoint outputs greeting to stdout"
            )]
            {
                println!("{message}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            #[expect(
                clippy::print_stderr,
                reason = "CLI entrypoint reports errors to stderr"
            )]
            {
                eprintln!("error: {err}");
            }
            ExitCode::FAILURE
        }
    }
}
