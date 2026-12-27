use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};

use earshot_lib::store::Store;
use earshot_lib::store::settings::LET_AI_APPS_READ;
use earshot_lib::vault::keeper::{KeyFile, KeyKeeper};
use earshot_lib::vault::key::DatabaseKey;
use serde_json::{Value, json};

const DEVELOPMENT_FOLDER: &str = "Library/Application Support/com.tedpresley.earshot.dev";

fn open_the_app(home: &Path) -> Store {
    let folder = home.join(DEVELOPMENT_FOLDER);
    std::fs::create_dir_all(&folder).unwrap();
    let key = DatabaseKey::from_bytes([1; 32]);
    std::fs::write(folder.join("database.key"), key.recovery_key()).unwrap();
    Store::open(&folder.join("earshot.db"), &key).unwrap()
}

fn start_the_server(home: &Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_earshot"))
        .arg("mcp")
        .env("HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn send(server: &mut Child, message: Value) {
    writeln!(server.stdin.as_mut().unwrap(), "{message}").unwrap();
}

fn open_network_files(server: &Child) -> String {
    let output = Command::new("/usr/sbin/lsof")
        .args(["-a", "-n", "-P", "-i", "-p", &server.id().to_string()])
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn the_program_answers_an_ai_app_and_leaves_no_trace() {
    let home = tempfile::tempdir().unwrap();
    let app = open_the_app(home.path());
    app.set_switch(LET_AI_APPS_READ, true).unwrap();
    KeyFile::new(home.path().join(DEVELOPMENT_FOLDER))
        .allow_ai_apps(true)
        .unwrap();
    let id = app.create_meeting("Xylophonist").unwrap().id;
    let mut server = start_the_server(home.path());
    let mut answers = BufReader::new(server.stdout.take().unwrap()).lines();
    let mut answer =
        || -> Value { serde_json::from_str(&answers.next().unwrap().unwrap()).unwrap() };

    send(
        &mut server,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": { "name": "plain-client", "version": "1" } } }),
    );
    let greeting = answer();
    send(
        &mut server,
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
    );
    send(
        &mut server,
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": { "name": "get_meeting", "arguments": { "meeting_id": id } } }),
    );
    let meeting = answer();

    assert_eq!(greeting["result"]["serverInfo"]["title"], "Earshot Notes");
    assert!(greeting["result"]["instructions"].is_string());
    assert!(meeting.to_string().contains("Xylophonist"), "{meeting}");
    assert_eq!(open_network_files(&server), "");

    drop(server.stdin.take());
    assert!(server.wait().unwrap().success());
    let mut errors = String::new();
    server
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut errors)
        .unwrap();
    assert_eq!(errors, "");
    assert!(!home.path().join("Library/Logs").exists());
}
