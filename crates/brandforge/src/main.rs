//! The `brandforge` binary.

use std::io::{self, Write};
use std::process::ExitCode;

use brandforge::cli::{Cli, run};
use clap::Parser;

/// The whole command; the long-form binary (`src/bin/`) calls it too.
pub fn main() -> ExitCode {
    let cli = Cli::parse(); // exits 2 on a usage error
    let mut out = io::stdout().lock();
    match run(&cli, &mut out).and_then(|code| out.flush().map(|()| code)) {
        Ok(code) => code,
        // A reader that stopped early (`| head`) is not a failure.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr(), "brandforge: {error}");
            ExitCode::FAILURE
        }
    }
}
