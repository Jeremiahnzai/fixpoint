fn main() {
    let mut attributes = tauri_build::Attributes::new();

    // Embed our own manifest for *every* target (app, tests, examples) instead of
    // letting tauri-build add it to the app binary only. Without it, test binaries
    // fail to start on Windows (missing Common Controls v6). The manifest also pins
    // `requestedExecutionLevel = asInvoker`: the main app never asks for elevation (H2).
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        attributes = attributes
            .windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest());
        let dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by cargo");
        let manifest = std::path::Path::new(&dir).join("windows-app-manifest.xml");
        println!("cargo:rerun-if-changed=windows-app-manifest.xml");
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
    }

    tauri_build::try_build(attributes).expect("tauri-build failed");
}
