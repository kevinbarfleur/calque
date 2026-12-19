//! Runs the fake service until stopped.
//!
//! ```text
//! fake-service [--port <n>] [--recordings <directory>]
//! ```
//!
//! Without `--port` it takes a free port. It prints the address it serves
//! on, then answers until killed or interrupted.

use fake_service::{FakeService, Recordings};
use std::path::PathBuf;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let mut port = 0;
    let mut directory = Recordings::directory();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next();
        match (arg.as_str(), value) {
            ("--port", Some(value)) => {
                port = value
                    .parse()
                    .map_err(|_| std::io::Error::other(format!("not a port: {value}")))?;
            }
            ("--recordings", Some(value)) => directory = PathBuf::from(value),
            (other, _) => {
                return Err(std::io::Error::other(format!(
                    "unknown argument `{other}`; usage: fake-service [--port <n>] [--recordings <directory>]"
                )));
            }
        }
    }
    let fake = FakeService::start(Recordings::load(&directory)?, port).await?;
    // As the core: the application that starts it gives the person's token.
    let token = std::env::var("LEVELSMITH_JOUEUR_TOKEN").ok();
    fake.set_joueur_token(token.as_deref().filter(|token| !token.is_empty()));
    println!("Levelsmith fake service on {}", fake.url());
    tokio::signal::ctrl_c().await?;
    Ok(())
}
