//! `hf_server` — a standalone Hearthfall relay (one lobby per process).
//!
//! Usage: `hf_server [--port <port>]` (default 47800; 0 picks an ephemeral
//! port). The process prints the bound address and parks until it is killed.

use std::process::ExitCode;

use hf_net::protocol::DEFAULT_PORT;
use hf_net::server::start_server;

fn main() -> ExitCode {
    let port = match parse_port(std::env::args().skip(1)) {
        Ok(port) => port,
        Err(message) => {
            eprintln!("hf_server: {message}");
            eprintln!("usage: hf_server [--port <port>]");
            return ExitCode::from(1);
        }
    };
    let handle = match start_server(port) {
        Ok(handle) => handle,
        Err(err) => {
            eprintln!("hf_server: cannot listen on port {port}: {err}");
            return ExitCode::from(1);
        }
    };
    println!("hf_server listening on 0.0.0.0:{}", handle.local_port);
    // Keep the handle (and therefore the relay) alive until the process dies.
    loop {
        std::thread::park();
    }
}

/// Accepts `--port <n>` and `--port=<n>` in any order; no other arguments.
fn parse_port<I: Iterator<Item = String>>(mut args: I) -> Result<u16, String> {
    let mut port = DEFAULT_PORT;
    while let Some(arg) = args.next() {
        let value = if arg == "--port" {
            args.next()
                .ok_or_else(|| "--port needs a value".to_string())?
        } else if let Some(value) = arg.strip_prefix("--port=") {
            value.to_string()
        } else {
            return Err(format!("unexpected argument '{arg}'"));
        };
        port = value
            .parse()
            .map_err(|_| format!("invalid port '{value}' (expected 0..=65535)"))?;
    }
    Ok(port)
}
