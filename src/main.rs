mod app;
pub mod config;
pub mod extensions;
mod input;
mod layout;
pub mod rpc;
mod state;
mod ui;

use std::env;
use std::io::BufRead;

use anyhow::Result;

use app::App;

fn extension_worker_id(args: &[String]) -> Option<&str> {
    match args {
        [_, flag, worker_id, ..] if flag == "--extension-worker" => Some(worker_id.as_str()),
        _ => None,
    }
}

fn drain_extension_worker_stdin(reader: &mut impl BufRead) -> Result<()> {
    let mut buf = String::new();

    while reader.read_line(&mut buf)? != 0 {
        buf.clear();
    }

    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();

    if let Some(_id) = extension_worker_id(&args) {
        let stdin = std::io::stdin();
        let mut handle = stdin.lock();
        drain_extension_worker_stdin(&mut handle)?;
        return Ok(());
    }

    let cwd = env::current_dir()?;
    let mut app = App::new(&cwd)?;
    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn extension_worker_id_detects_worker_mode() {
        let args = vec![
            "vimai".to_string(),
            "--extension-worker".to_string(),
            "git".to_string(),
        ];
        assert_eq!(extension_worker_id(&args), Some("git"));
        assert_eq!(extension_worker_id(&["vimai".to_string()]), None);
    }

    #[test]
    fn drain_extension_worker_stdin_reads_until_eof() {
        let input = b"first line\nsecond line\n";
        let mut cursor = Cursor::new(input.as_slice());
        drain_extension_worker_stdin(&mut cursor).expect("stdin drain should succeed");
        assert_eq!(cursor.position(), input.len() as u64);
    }
}
