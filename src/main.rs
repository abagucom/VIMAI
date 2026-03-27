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
    
    
    
    if args.len() >= 3 && args[1] == "--extension-worker" {
        let _id = &args[2];
        
        let stdin = std::io::stdin();
        let mut handle = stdin.lock();
        let mut buf = String::new();
        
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
    

    #[test]
    fn test_main_noop() {
        assert!(true); 
    }
}
