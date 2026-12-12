//! Guided checks (§6.5): short manual checks for the parts FixPoint can't verify.

use fp_model::{FeatureId, GuidedCheck};

fn check(title: &str, seconds: u32, steps: &[&str]) -> GuidedCheck {
    GuidedCheck { title: title.to_owned(), seconds, steps: steps.iter().map(|s| (*s).to_owned()).collect() }
}

pub fn for_feature(feature: FeatureId) -> GuidedCheck {
    match feature {
        FeatureId::Wifi => check(
            "Check Wi-Fi in 30 seconds",
            30,
            &[
                "Open Quick Settings (Windows key + A) and make sure Airplane mode is off.",
                "Make sure the Wi-Fi tile is on.",
                "Pick a network you know works and connect to it.",
            ],
        ),
        FeatureId::Bluetooth => check(
            "Check Bluetooth in 30 seconds",
            30,
            &[
                "Open Quick Settings (Windows key + A) and make sure the Bluetooth tile is on.",
                "Turn on a Bluetooth device nearby and put it in pairing mode.",
                "Open Settings › Bluetooth & devices › Add device and check that it's listed.",
            ],
        ),
        FeatureId::MobileHotspot => check(
            "Check the mobile hotspot in a minute",
            60,
            &[
                "Make sure this PC is connected to the internet.",
                "Open Settings › Network & internet › Mobile hotspot and turn it on.",
                "On your phone, look for the network name shown there and connect to it.",
            ],
        ),
        FeatureId::AudioOut => check(
            "Check sound output in 30 seconds",
            30,
            &[
                "Click the speaker icon in the taskbar and make sure the volume isn't muted.",
                "Open Settings › System › Sound and pick the speakers or headphones you expect.",
                "Under the output device, use Test (or play a short video) and listen.",
            ],
        ),
        FeatureId::AudioIn => check(
            "Check the microphone in 30 seconds",
            30,
            &[
                "Open Settings › System › Sound and pick your microphone under Input.",
                "Speak normally and watch the input volume bar move.",
                "If it doesn't move, check for a mute switch or key on the PC or headset.",
            ],
        ),
        FeatureId::Camera => check(
            "Check the camera in 30 seconds",
            30,
            &[
                "Check for a privacy shutter or camera key on the PC and open it.",
                "Close apps that might be using the camera (video calls, for example).",
                "Open the Camera app and check that you see a picture.",
            ],
        ),
        FeatureId::Touchpad => check(
            "Check the touchpad in 30 seconds",
            30,
            &[
                "Open Settings › Bluetooth & devices › Touchpad and make sure it's on.",
                "Some laptops have an Fn key that turns the touchpad off: press it once and try again.",
                "Move a finger across the pad and tap once to click.",
            ],
        ),
        FeatureId::KeyboardBacklight => check(
            "Check the Fn keys and backlight in 30 seconds",
            30,
            &[
                "Find the key with a backlight symbol (often Fn + F5, F9, F10 or Space).",
                "Press it a few times: the backlight should step through its levels.",
                "Press Fn + a volume key and check that the volume changes.",
                "If nothing happens, the maker's keyboard app may need to be running.",
            ],
        ),
    }
}
