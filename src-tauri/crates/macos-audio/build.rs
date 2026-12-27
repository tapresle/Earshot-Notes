fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    for file in [
        "native/audio_tap.m",
        "native/audio_tap.h",
        "native/accessibility.m",
        "native/accessibility.h",
        "native/hover.m",
        "native/keychain.m",
        "native/keychain.h",
    ] {
        println!("cargo:rerun-if-changed={file}");
    }
    cc::Build::new()
        .file("native/audio_tap.m")
        .file("native/accessibility.m")
        .file("native/hover.m")
        .file("native/keychain.m")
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
