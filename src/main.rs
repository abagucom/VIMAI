mod app;
pub mod config;
pub mod extensions;
mod layout;
pub mod rpc;
mod state;

use std::env;

use anyhow::Result;

use app::App;
use std::io::BufRead;

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    // Worker mode: run a lightweight extension worker that keeps a process
    // alive for the given extension id so the main app can query its pid
    // for CPU/RAM. Usage: `vimai --extension-worker <id>`
    if args.len() >= 3 && args[1] == "--extension-worker" {
        let _id = &args[2];
        // Simple worker: block on stdin until EOF (parent will keep it alive)
        let stdin = std::io::stdin();
        let mut handle = stdin.lock();
        let mut buf = String::new();
        // Read until EOF; don't busy-loop so CPU stays minimal.
        while let Ok(n) = handle.read_line(&mut buf) {
            if n == 0 {
                break;
            }
            buf.clear();
        }
        return Ok(());
    }

    let cwd = env::current_dir()?;
    let mut app = App::new(&cwd)?;
    app.run()
}

#[cfg(test)]
mod tests {
    // use super::*;

    #[test]
    fn test_main_noop() {
        assert!(true); // Just a placeholder to ensure main has a test module
    }
}
