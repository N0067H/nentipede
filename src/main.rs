use std::{env, error::Error, path::PathBuf};

use directories::BaseDirs;
use rmcp::{ServiceExt, transport::stdio};

use server::Server;
use store::Store;

mod server;
mod store;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args_os().skip(1);

    let workspace = match args.next() {
        None => env::current_dir().map_err(|_| "Invalid workspace")?,
        Some(arg) if arg == "--workspace" => PathBuf::from(args.next().ok_or("Invalid workspace")?),
        Some(_) => return Err("Usage: nentipede [--workspace <path>]".into()),
    };

    if args.next().is_some() {
        return Err("Usage: nentipede [--workspace <path>]".into());
    }

    let workspace = workspace.canonicalize().map_err(|_| "Invalid workspace")?;
    if !workspace.is_dir() {
        return Err("Invalid workspace".into());
    }

    let data = BaseDirs::new().ok_or("Storage initialization failure")?;
    let store = Store::new(&workspace, &data.data_dir().join("nentipede/checkpoints"))?;

    Server::new(store).serve(stdio()).await?.waiting().await?;

    Ok(())
}
