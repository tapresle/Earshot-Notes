use std::path::Path;

use super::*;

#[test]
fn the_server_reads_the_folder_of_the_app() {
    let tauri: serde_json::Value =
        serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();

    assert_eq!(tauri["identifier"], APP_IDENTIFIER);
    assert_eq!(
        installed_dir(Path::new("/Users/sam")),
        Path::new("/Users/sam/Library/Application Support/com.tedpresley.earshot")
    );
}
