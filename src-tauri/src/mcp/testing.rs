use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use super::access::Access;
use super::{runtime, serve};
use crate::store::Store;
use crate::store::settings::LET_AI_APPS_READ;
use crate::vault::keeper::KeyKeeper;
use crate::vault::keeper::testing::FakeKeeper;
use crate::vault::open::DATABASE_FILE;
use crate::vault::place::Place;
use crate::vault::testing::key;

pub(super) const WITHOUT_INITIALIZE: &str = "2026-07-28";
pub(super) const VERSIONS: [&str; 5] = [
    "2024-11-05",
    "2025-03-26",
    "2025-06-18",
    "2025-11-25",
    WITHOUT_INITIALIZE,
];

pub(super) struct Mac {
    dir: tempfile::TempDir,
    pub(super) keeper: Arc<FakeKeeper>,
}

impl Mac {
    pub(super) fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
            keeper: Arc::new(FakeKeeper::holding(key(1))),
        }
    }

    pub(super) fn with_access_on() -> (Self, Store) {
        let mac = Self::new();
        let app = mac.open_the_app();
        app.set_switch(LET_AI_APPS_READ, true).unwrap();
        mac.keeper.allow_ai_apps(true).unwrap();
        (mac, app)
    }

    pub(super) fn folder(&self) -> &Path {
        self.dir.path()
    }

    pub(super) fn open_the_app(&self) -> Store {
        Store::open(&self.dir.path().join(DATABASE_FILE), &key(1)).unwrap()
    }

    pub(super) fn access(&self) -> Access {
        Access::new(Place {
            dir: self.dir.path().to_path_buf(),
            keeper: self.keeper.clone(),
            installed_models: None,
        })
    }

    pub(super) fn call(&self, tool: &str, arguments: Value) -> Value {
        self.call_with(VERSIONS[3], tool, arguments)
    }

    pub(super) fn call_with(&self, version: &str, tool: &str, arguments: Value) -> Value {
        self.request(
            version,
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        )
    }

    pub(super) fn request(&self, version: &str, method: &str, params: Value) -> Value {
        let messages = conversation(version, method, params);
        let access = self.access();
        runtime().unwrap().block_on(async move {
            let (client, server) = tokio::io::duplex(1 << 20);
            let (input, output) = tokio::io::split(server);
            let serving = async { serve(access, input, output).await.unwrap() };
            let asking = async {
                let (answers, mut requests) = tokio::io::split(client);
                for message in messages {
                    requests
                        .write_all(format!("{message}\n").as_bytes())
                        .await
                        .unwrap();
                }
                let answer = answer_to(2, answers).await;
                requests.shutdown().await.unwrap();
                answer
            };
            tokio::join!(serving, asking).1
        })
    }
}

fn conversation(version: &str, method: &str, mut params: Value) -> Vec<Value> {
    let client = json!({ "name": "plain-client", "version": "1" });
    if version == WITHOUT_INITIALIZE {
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": version,
            "io.modelcontextprotocol/clientInfo": client,
            "io.modelcontextprotocol/clientCapabilities": {},
        });
        return vec![json!({ "jsonrpc": "2.0", "id": 2, "method": method, "params": params })];
    }
    vec![
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": version, "capabilities": {}, "clientInfo": client } }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": method, "params": params }),
    ]
}

async fn answer_to(id: i64, answers: impl tokio::io::AsyncRead + Unpin) -> Value {
    let mut lines = BufReader::new(answers).lines();
    while let Some(line) = lines.next_line().await.unwrap() {
        let message: Value = serde_json::from_str(&line).unwrap();
        if message["id"] == id {
            return message;
        }
    }
    panic!("the server closed without an answer");
}

pub(super) fn text_of(answer: &Value) -> &str {
    answer["result"]["content"][0]["text"].as_str().unwrap()
}

pub(super) fn json_of(answer: &Value) -> Value {
    assert_ne!(answer["result"]["isError"], true, "{answer}");
    serde_json::from_str(text_of(answer)).unwrap()
}

pub(super) fn refusal_of(answer: &Value) -> &str {
    assert_eq!(answer["result"]["isError"], true, "{answer}");
    text_of(answer)
}
