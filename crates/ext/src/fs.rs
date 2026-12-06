use std::path::PathBuf;

use abi_stable::std_types::RResult;

use crate::abi;

pub fn get_plugin_data_dir() -> Result<PathBuf, String> {
    match abi::plugin().get_plugin_data_dir() {
        RResult::ROk(path) => Ok(PathBuf::from(path.into_string())),
        RResult::RErr(err) => Err(err.into_string()),
    }
}
