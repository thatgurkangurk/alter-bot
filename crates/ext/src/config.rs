use alterconfig::Config;

use crate::{abi, plugin::protocol::config::GetConfig};

pub fn get_config() -> Result<Config, String> {
    abi::call_host(GetConfig)
}
