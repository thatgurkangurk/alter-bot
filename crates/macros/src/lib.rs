use proc_macro::TokenStream;
use proc_macro2::{Group, Ident, Punct, Spacing, TokenTree};

#[allow(unused_imports, clippy::single_component_path_imports)]
use twilight_interactions_derive; // its just here to let clippy know that we actually _DO_ need this dependency

#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::cargo,
    warnings
)]
mod upstream {
    include!(concat!(env!("OUT_DIR"), "/upstream/lib.rs"));
}

fn rewrite_paths(stream: proc_macro2::TokenStream) -> proc_macro2::TokenStream {
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;

    while let Some(token) = tokens.get(i) {
        if let Some(
            [
                TokenTree::Punct(p1),
                TokenTree::Punct(p2),
                TokenTree::Ident(ident),
            ],
        ) = tokens.get(i..i + 3)
            && p1.as_char() == ':'
            && p2.as_char() == ':'
            && (ident == "twilight_interactions" || ident == "twilight_model")
        {
            let span = ident.span();
            out.push(TokenTree::Punct(Punct::new(':', Spacing::Joint)));
            out.push(TokenTree::Punct(Punct::new(':', Spacing::Alone)));
            out.push(TokenTree::Ident(Ident::new("alterbot", span)));
            out.push(TokenTree::Punct(Punct::new(':', Spacing::Joint)));
            out.push(TokenTree::Punct(Punct::new(':', Spacing::Alone)));
            out.push(TokenTree::Ident(ident.clone()));
            i += 3;
            continue;
        }

        match token {
            TokenTree::Ident(ident)
                if ident == "twilight_interactions" || ident == "twilight_model" =>
            {
                let span = ident.span();
                let ends_with_colons = matches!(
                    out.as_slice(),
                    [.., TokenTree::Punct(p1), TokenTree::Punct(p2)]
                        if p1.as_char() == ':' && p2.as_char() == ':'
                );

                if !ends_with_colons {
                    out.push(TokenTree::Punct(Punct::new(':', Spacing::Joint)));
                    out.push(TokenTree::Punct(Punct::new(':', Spacing::Alone)));
                }
                out.push(TokenTree::Ident(Ident::new("alterbot", span)));
                out.push(TokenTree::Punct(Punct::new(':', Spacing::Joint)));
                out.push(TokenTree::Punct(Punct::new(':', Spacing::Alone)));
                out.push(TokenTree::Ident(ident.clone()));
            }
            TokenTree::Group(g) => {
                let mut new_group = Group::new(g.delimiter(), rewrite_paths(g.stream()));
                new_group.set_span(g.span());
                out.push(TokenTree::Group(new_group));
            }
            other => out.push(other.clone()),
        }
        i += 1;
    }

    out.into_iter().collect()
}

macro_rules! wrap_derive {
    ($fn_name:ident => $derive_name:ident, $($attr:ident),+) => {
        #[allow(non_snake_case)]
        #[proc_macro_derive($derive_name, attributes($($attr),+))]
        pub fn $derive_name(input: TokenStream) -> TokenStream {
            let expanded = upstream::$fn_name(input);
            rewrite_paths(expanded.into()).into()
        }
    };
}

wrap_derive!(__upstream_command_model => CommandModel, command);
wrap_derive!(__upstream_create_command => CreateCommand, command);
wrap_derive!(__upstream_command_option => CommandOption, command, option);
wrap_derive!(__upstream_create_option => CreateOption, command, option);
