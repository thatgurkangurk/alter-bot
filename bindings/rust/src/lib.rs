#[allow(dead_code, clippy::all)]
#[doc(hidden)]
pub mod alterbot;

#[macro_export]
macro_rules! export_plugin {
    ($ty:ident) => {
        $crate::alterbot::export!($ty with_types_in $crate::alterbot);
    };
}

pub mod ext {
    pub use crate::alterbot::{
        alterbot::{
            discord,
            plugin::{self, host, types},
            util,
        },
        Guest,
    };
    pub use crate::export_plugin as export;
}
