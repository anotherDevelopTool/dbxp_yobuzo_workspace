mod agy;
mod db;
mod discovery;
mod mcp;
mod plugin;
mod runner;
mod web;

use dbx_plugin_sdk::{PluginMetadata, PluginServer};
use plugin::WorkflowPlugin;

fn main() -> std::io::Result<()> {
    let metadata = PluginMetadata::new("io.dbx.workflow", env!("CARGO_PKG_VERSION"));
    let plugin = WorkflowPlugin::new().map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    PluginServer::new(metadata, plugin).serve()
}
