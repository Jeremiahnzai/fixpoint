//! Bridges the engine's streams to the WebView, and stops their work while minimised.

use std::sync::atomic::Ordering;

use fp_engine::Sink;
use tauri::ipc::{Channel, IpcResponse};
use tauri::{Manager, Window, WindowEvent};

use crate::AppState;

/// One subscriber: a Tauri channel. A failed send means the page is gone.
pub struct ChannelSink<T: IpcResponse>(pub Channel<T>);

impl<T: IpcResponse + Send> Sink<T> for ChannelSink<T> {
    fn send(&self, msg: T) -> bool {
        self.0.send(msg).is_ok()
    }
}

/// Pause the live and process streams and hide the WebView2 control while the window is
/// minimised (§8: "0 work when minimised"). WebView2 doesn't notice minimisation on its own.
/// Opt-in screen time keeps running: counting other apps' time is its whole purpose.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if !matches!(event, WindowEvent::Resized(_)) {
        return;
    }
    let minimized = window.is_minimized().unwrap_or(false);
    let Some(state) = window.try_state::<AppState>() else {
        return;
    };
    if state.minimized.swap(minimized, Ordering::SeqCst) == minimized {
        return;
    }
    state.live.set_paused(minimized);
    state.processes.set_paused(minimized);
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
