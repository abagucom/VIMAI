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
