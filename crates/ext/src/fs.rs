use std::path::PathBuf;

use crate::{abi, plugin::protocol::fs::GetPluginDataDir};

pub fn get_plugin_data_dir() -> Result<PathBuf, String> {
    abi::call_host(GetPluginDataDir)
}
