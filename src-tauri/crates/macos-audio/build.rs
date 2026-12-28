fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    println!("cargo:rerun-if-changed=native");
    cc::Build::new()
        .files([
            "native/accessibility.m",
            "native/app.m",
            "native/audio_tap.m",
            "native/core_audio.m",
            "native/hover.m",
            "native/keychain.m",
            "native/mic_users.m",
            "native/notifications.m",
            "native/output_device.m",
            "native/permissions.m",
        ])
        .flag("-fobjc-arc")
        .flag("-Wall")
        .flag("-Wextra")
        .flag("-Werror")
        .compile("gc_audio_tap");
    for framework in [
        "AVFoundation",
        "AppKit",
        "ApplicationServices",
        "CoreAudio",
        "Foundation",
        "LocalAuthentication",
        "Security",
        "ServiceManagement",
        "UserNotifications",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}
