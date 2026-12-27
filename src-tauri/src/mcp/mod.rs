mod access;
mod arguments;
mod results;
mod server;
pub mod setup;
#[cfg(test)]
mod testing;

use std::error::Error;
use std::path::Path;
use std::sync::Arc;

use rmcp::ServiceExt;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::runtime::{self, Runtime};

use crate::vault::place::Place;
use access::Access;
use server::MeetingServer;

pub const ARGUMENT: &str = "mcp";
const SERVER_NAME: &str = "earshot";

const APP_IDENTIFIER: &str = "com.tedpresley.earshot";

pub fn run() -> Result<(), Box<dyn Error>> {
    let home = std::env::home_dir().ok_or("this Mac account has no home folder")?;
    let place = Place::new(&installed_dir(&home), macos_audio::keychain_group());
    runtime()?.block_on(serve(
        Access::new(place),
        tokio::io::stdin(),
        tokio::io::stdout(),
    ))
}

fn runtime() -> std::io::Result<Runtime> {
    runtime::Builder::new_current_thread().enable_time().build()
}

fn installed_dir(home: &Path) -> std::path::PathBuf {
    home.join("Library/Application Support")
        .join(APP_IDENTIFIER)
}

async fn serve(
    access: Access,
    input: impl AsyncRead + Send + Unpin + 'static,
    output: impl AsyncWrite + Send + Unpin + 'static,
) -> Result<(), Box<dyn Error>> {
    let server = MeetingServer::new(Arc::new(access))
        .serve((input, output))
        .await?;
    server.waiting().await?;
    Ok(())
}

#[cfg(test)]
mod tests;
