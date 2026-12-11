// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().skip(1).any(|a| a == "--snapshot") {
        let json = fixpoint_desktop::snapshot_json();
        println!("{json}");
        return;
    }
    fixpoint_desktop::run();
}
