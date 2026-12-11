//! FixPoint Tauri shell: commands, events, window and capabilities.
//!
//! Heavy work never happens here; it lives in the `fp-*` crates so it can be tested
//! headless. Commands are registered through tauri-specta, which also generates the
//! TypeScript bindings (`apps/desktop/src/lib/bindings.ts`).

mod commands;

use tauri_specta::{collect_commands, Builder};

/// Where the generated bindings are written, relative to this crate.
pub const BINDINGS_PATH: &str = "../src/lib/bindings.ts";

/// The single source of truth for the IPC surface.
pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![commands::app_info, commands::startup_elapsed_ms])
        // Model types the UI already renders, exported ahead of the commands that use them.
        .typ::<fp_model::Finding>()
        .typ::<fp_model::Grade>()
        .typ::<fp_model::DeviceState>()
        .typ::<fp_model::RepairPlan>()
        .typ::<fp_model::Outcome>()
        .typ::<fp_model::Capability>()
        .typ::<fp_model::Availability<f64>>()
}

/// Write `bindings.ts`. Used by the `export_bindings` test and by debug runs.
pub fn export_bindings(path: &std::path::Path) {
    specta_builder()
        .export(
            specta_typescript::Typescript::default()
                .header("// @ts-nocheck\n/* eslint-disable */"),
            path,
        )
        .expect("failed to export TypeScript bindings");
}

pub fn run() {
    commands::PROCESS_START.get_or_init(std::time::Instant::now);
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    export_bindings(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(BINDINGS_PATH));

    tauri::Builder::default()
        .invoke_handler(builder.invoke_handler())
        .run(tauri::generate_context!())
        .expect("error while running FixPoint");
}

#[cfg(test)]
mod tests {
    /// Regenerates the bindings; CI fails if the committed file is out of date.
    #[test]
    fn export_bindings() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(super::BINDINGS_PATH);
        super::export_bindings(&path);
        let text = std::fs::read_to_string(&path).expect("bindings were written");
        assert!(text.contains("appInfo"), "app_info command must be exported");
    }
}
