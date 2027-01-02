mod aws;
mod aws_api;
mod config;
mod firebase;
mod locust;
mod mcp;
mod monitor;
mod playground;
mod playground_mcp;
mod plugin;
mod process_util;
mod proxy;
mod salesforce;
mod scope;
mod sf_api;
mod ssm;

use dbx_plugin_sdk::{PluginMetadata, PluginServer};
use plugin::DashboardPlugin;

fn main() -> std::io::Result<()> {
    let metadata = PluginMetadata::new("io.dbx.yobuzo-dashboard", env!("CARGO_PKG_VERSION"));
    let plugin = DashboardPlugin::new();
    PluginServer::new(metadata, plugin).serve()
}
