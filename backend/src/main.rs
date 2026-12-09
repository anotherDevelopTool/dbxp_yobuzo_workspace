mod annotate;
mod capture;
mod clipboard;
mod media;
mod model;
mod permission;
mod plugin;
mod prefs;
mod record;
mod reveal;
mod store;
mod util;
#[cfg(windows)]
mod win_region;
mod window_filter;

use std::sync::{Arc, Mutex};

use dbx_plugin_sdk::{PluginMetadata, PluginServer};

use plugin::Plugin;
use store::HistoryStore;
use util::{history_path, log_stderr};

#[cfg(windows)]
fn enable_per_monitor_dpi_awareness() {
    // Fallback when the binary is built without the MSVC embedded manifest (e.g. tests or GNU).
    // Must run before any Win32/GDI/xcap call locks the process DPI context.
    #[link(name = "user32")]
    extern "system" {
        fn SetProcessDpiAwarenessContext(value: isize) -> i32;
    }
    const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

fn main() -> std::io::Result<()> {
    #[cfg(windows)]
    enable_per_monitor_dpi_awareness();

    let store = Arc::new(Mutex::new(HistoryStore::load(history_path())));
    log_stderr(format!("history path: {}", history_path().display()));

    let metadata = PluginMetadata::new("io.dbx.screenshot", env!("CARGO_PKG_VERSION"));
    let plugin = Plugin::new(store);
    PluginServer::new(metadata, plugin).serve()
}
