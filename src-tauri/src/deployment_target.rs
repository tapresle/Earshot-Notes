fn cargo_deployment_target() -> Option<&'static str> {
    include_str!("../.cargo/config.toml")
        .lines()
        .find_map(|line| line.strip_prefix("MACOSX_DEPLOYMENT_TARGET = \""))
        .and_then(|rest| rest.strip_suffix('"'))
}

#[test]
fn the_bundle_requires_the_macos_version_the_code_is_built_for() {
    let tauri: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    let bundle = tauri["bundle"]["macOS"]["minimumSystemVersion"].as_str();

    let cargo = cargo_deployment_target();

    assert!(cargo.is_some(), "no MACOSX_DEPLOYMENT_TARGET line");
    assert_eq!(bundle, cargo);
}
