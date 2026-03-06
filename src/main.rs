pub mod config;
pub mod extensions;
pub mod rpc;
mod app;
mod layout;
mod state;

use std::env;

use anyhow::Result;

use app::App;

fn main() -> Result<()> {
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
