#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::error::Error;

use earshot_lib::mcp;

fn main() -> Result<(), Box<dyn Error>> {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|argument| argument == mcp::ARGUMENT)
    {
        return mcp::run();
    }
    earshot_lib::run();
    Ok(())
}
