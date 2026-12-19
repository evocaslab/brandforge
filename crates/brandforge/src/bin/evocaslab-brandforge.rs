//! `evocaslab-brandforge`: the collision-proof long form of the `brandforge` command, with the same behaviour.

use std::process::ExitCode;

#[path = "../main.rs"]
mod command;

fn main() -> ExitCode {
    command::main()
}
