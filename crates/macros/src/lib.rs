use proc_macro2::{Group, Ident, Punct, Spacing, TokenTree};

include!(concat!(env!("OUT_DIR"), "/upstream/lib.rs"));

fn rewrite_paths(stream: proc_macro2::TokenStream) -> proc_macro2::TokenStream {
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;

    while i < tokens.len() {
        if i + 2 < tokens.len()
            && matches!(&tokens[i], TokenTree::Punct(p) if p.as_char() == ':')
            && matches!(&tokens[i + 1], TokenTree::Punct(p) if p.as_char() == ':')
            && let TokenTree::Ident(ident) = &tokens[i + 2]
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

        match &tokens[i] {
            TokenTree::Ident(ident)
                if ident == "twilight_interactions" || ident == "twilight_model" =>
            {
                let span = ident.span();
                let ends_with_colons = out.len() >= 2
                    && matches!(&out[out.len() - 1], TokenTree::Punct(p) if p.as_char() == ':')
                    && matches!(&out[out.len() - 2], TokenTree::Punct(p) if p.as_char() == ':');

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
            let expanded = $fn_name(input);
            rewrite_paths(expanded.into()).into()
        }
    };
}

wrap_derive!(__upstream_command_model => CommandModel, command);
wrap_derive!(__upstream_create_command => CreateCommand, command);
wrap_derive!(__upstream_command_option => CommandOption, command, option);
wrap_derive!(__upstream_create_option => CreateOption, command, option);
