mod plugin;
mod upstream;

use proc_macro::TokenStream;

#[allow(unused_imports, clippy::single_component_path_imports)]
use twilight_interactions_derive; // keeps clippy aware that this build-time dependency is required

macro_rules! wrap_derive {
    ($fn_name:ident =>$derive_name:ident, $($attr:ident),+) => {
        #[allow(non_snake_case)]
        #[proc_macro_derive($derive_name, attributes($($attr),+))]
        pub fn $derive_name(input: TokenStream) -> TokenStream {
            let expanded = upstream::$fn_name(input);
            upstream::rewrite_paths(expanded.into()).into()
        }
    };
}

wrap_derive!(__upstream_command_model => CommandModel, command);
wrap_derive!(__upstream_create_command => CreateCommand, command);
wrap_derive!(__upstream_command_option => CommandOption, command, option);
wrap_derive!(__upstream_create_option => CreateOption, command, option);

#[proc_macro_attribute]
pub fn plugin(attr: TokenStream, item: TokenStream) -> TokenStream {
    plugin::expand(attr, item)
}
