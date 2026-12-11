//! Bridges the engine's live sampler to the WebView, and stops all work while minimised.

use std::sync::atomic::Ordering;

use fp_engine::SampleSink;
use fp_model::LiveMessage;
use tauri::ipc::Channel;
use tauri::{Manager, Window, WindowEvent};

use crate::AppState;

/// One subscriber: a Tauri channel. A failed send means the page is gone.
pub struct ChannelSink(pub Channel<LiveMessage>);

impl SampleSink for ChannelSink {
    fn send(&self, msg: LiveMessage) -> bool {
        self.0.send(msg).is_ok()
    }
}

/// Pause sampling and hide the WebView2 control while the window is minimised (§8:
/// "0 work when minimised"). WebView2 doesn't notice minimisation on its own.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if !matches!(event, WindowEvent::Resized(_)) {
        return;
    }
    let minimized = window.is_minimized().unwrap_or(false);
    let state = window.state::<AppState>();
    if state.minimized.swap(minimized, Ordering::SeqCst) == minimized {
        return;
    }
    state.live.set_paused(minimized);
    set_webview_visible(window, !minimized);
}

#[cfg(windows)]
fn set_webview_visible(window: &Window, visible: bool) {
    if let Some(webview) = window.app_handle().get_webview_window(window.label()) {
        let _ = webview.with_webview(move |platform| {
            // SAFETY: Tauri runs this on the UI thread with the window's live controller.
            unsafe {
                let _ = platform.controller().SetIsVisible(visible);
            }
        });
    }
}

#[cfg(not(windows))]
fn set_webview_visible(_window: &Window, _visible: bool) {}
