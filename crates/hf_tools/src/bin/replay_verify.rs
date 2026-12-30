//! Headless replay verifier: `replay_verify <file.hfr>`.

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use hf_net::replay::read_replay;

fn main() -> ExitCode {
    let Some(arg) = env::args_os().nth(1) else {
        println!("replay FAIL missing <file.hfr> argument");
        return ExitCode::from(1);
    };
    let replay = match read_replay(&PathBuf::from(arg)) {
        Ok(replay) => replay,
        Err(err) => {
            println!("replay FAIL {err}");
            return ExitCode::from(1);
        }
    };
    match replay.verify() {
        Ok(checksum) => {
            println!("replay ok turn {} checksum {checksum}", replay.final_turn());
            ExitCode::SUCCESS
        }
        Err(err) => {
            println!("replay FAIL {err}");
            ExitCode::from(1)
        }
    }
}
