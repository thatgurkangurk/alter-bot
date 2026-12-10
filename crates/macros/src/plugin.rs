#![allow(clippy::option_if_let_else, clippy::format_push_string)]

use proc_macro::TokenStream;
use proc_macro2::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenTree};

struct PluginArgs {
    name: Option<String>,
    depends_on: Vec<String>,
    no_impl: bool,
}

struct EventHandler {
    fn_name: String,
    variant: String,
}

struct IpcHandler {
    fn_name: String,
    channel: String,
}

struct ParsedBody {
    cleaned_items: proc_macro2::TokenStream,
    init_fn: Option<String>,
    unload_fn: Option<String>,
    commands_fn: Option<String>,
    router_fn: Option<String>,
    has_raw_handle_event: bool,
    event_handlers: Vec<EventHandler>,
    bus_handlers: Vec<IpcHandler>,
    rpc_handlers: Vec<IpcHandler>,
}

pub fn expand(attr: TokenStream, item: TokenStream) -> TokenStream {
    let args = match parse_plugin_args(attr.into()) {
        Ok(parsed) => parsed,
        Err((msg, span)) => return compile_error(&msg, span),
    };

    let item_p2: proc_macro2::TokenStream = item.into();
    let tokens: Vec<TokenTree> = item_p2.clone().into_iter().collect();

    let mut kind = None;
    let mut target_ident = None;
    let mut body_stream = None;
    let mut brace_idx = None;

    for (idx, tok) in tokens.iter().enumerate() {
        if let TokenTree::Ident(kw) = tok {
            if kw == "struct" {
                kind = Some("struct");
                if let Some(TokenTree::Ident(id)) = tokens.get(idx + 1) {
                    target_ident = Some(id.clone());
                }
                break;
            }
            if kw == "impl" {
                kind = Some("impl");
                if let Some(TokenTree::Ident(id)) = tokens.get(idx + 1) {
                    target_ident = Some(id.clone());
                    if let Some(TokenTree::Group(g)) = tokens.get(idx + 2)
                        && g.delimiter() == Delimiter::Brace
                    {
                        body_stream = Some(g.stream());
                        brace_idx = Some(idx + 2);
                    }
                }
                break;
            }
            if kw == "mod" {
                kind = Some("mod");
                if let Some(TokenTree::Ident(id)) = tokens.get(idx + 1) {
                    target_ident = Some(id.clone());
                    if let Some(TokenTree::Group(g)) = tokens.get(idx + 2)
                        && g.delimiter() == Delimiter::Brace
                    {
                        body_stream = Some(g.stream());
                        brace_idx = Some(idx + 2);
                    }
                }
                break;
            }
        }
    }

    match (kind, target_ident, body_stream, brace_idx) {
        (Some("struct"), Some(ident), _, _) => expand_struct(item_p2, &ident, &args),
        (Some("impl"), Some(ident), Some(body), Some(idx)) => {
            expand_impl(&tokens, idx, &ident, body)
        }
        (Some("mod"), Some(ident), Some(body), Some(idx)) => {
            expand_mod(&tokens, idx, &ident, body, &args)
        }
        _ => compile_error(
            "`#[plugin]` can only be applied to a `struct`, inherent `impl` block, or inline `mod`",
            Span::call_site(),
        ),
    }
}

fn expand_struct(item: proc_macro2::TokenStream, ident: &Ident, args: &PluginArgs) -> TokenStream {
    let name_lit = match &args.name {
        Some(n) => format!("{n:?}"),
        None => "env!(\"CARGO_PKG_NAME\")".to_owned(),
    };
    let deps_list = args
        .depends_on
        .iter()
        .map(|d| format!("::std::string::String::from({d:?})"))
        .collect::<Vec<_>>()
        .join(", ");

    let standalone_guest = if args.no_impl {
        format!(
            "
            impl ::alterbot::Guest for {ident} {{
                fn name() -> ::std::string::String {{
                    <{ident} as __AlterbotPluginMeta>::__alterbot_name()
                }}

                fn depends_on() -> ::std::vec::Vec<::std::string::String> {{
                    <{ident} as __AlterbotPluginMeta>::__alterbot_depends_on()
                }}

                async fn init() -> ::std::result::Result<(), ::std::string::String> {{
                    ::alterbot::ipc::init_plugin_ipc(&<Self as ::alterbot::Guest>::name());
                    ::std::result::Result::Ok(())
                }}
            }}

            ::alterbot::export!({ident});
            "
        )
    } else {
        String::new()
    };

    let generated: proc_macro2::TokenStream = format!(
        "
        #[doc(hidden)]
        #[allow(non_camel_case_types)]
        pub trait __AlterbotPluginMeta {{
            fn __alterbot_name() -> ::std::string::String;
            fn __alterbot_depends_on() -> ::std::vec::Vec<::std::string::String>;
        }}

        impl __AlterbotPluginMeta for {ident} {{
            fn __alterbot_name() -> ::std::string::String {{
                ::std::string::String::from({name_lit})
            }}

            fn __alterbot_depends_on() -> ::std::vec::Vec<::std::string::String> {{
                vec![{deps_list}]
            }}
        }}

        {standalone_guest}
        "
    )
    .parse()
    .unwrap_or_default();

    let mut out = item;
    out.extend(generated);
    out.into()
}

fn expand_impl(
    header_tokens: &[TokenTree],
    brace_idx: usize,
    ident: &Ident,
    body: proc_macro2::TokenStream,
) -> TokenStream {
    let parsed = match parse_body(body) {
        Ok(p) => p,
        Err((msg, span)) => return compile_error(&msg, span),
    };

    let qualifier = format!("<{ident}>");
    let guest_methods = render_guest_methods(&qualifier, &parsed);

    let mut out = proc_macro2::TokenStream::new();
    out.extend(header_tokens[..brace_idx].iter().cloned());
    out.extend([TokenTree::Group(Group::new(
        Delimiter::Brace,
        parsed.cleaned_items,
    ))]);

    let generated: proc_macro2::TokenStream = format!(
        "
        impl ::alterbot::Guest for {ident} {{
            fn name() -> ::std::string::String {{
                <{ident} as __AlterbotPluginMeta>::__alterbot_name()
            }}

            fn depends_on() -> ::std::vec::Vec<::std::string::String> {{
                <{ident} as __AlterbotPluginMeta>::__alterbot_depends_on()
            }}

            {guest_methods}
        }}

        ::alterbot::export!({ident});
        "
    )
    .parse()
    .unwrap_or_default();

    out.extend(generated);
    out.into()
}

fn expand_mod(
    header_tokens: &[TokenTree],
    brace_idx: usize,
    mod_ident: &Ident,
    body: proc_macro2::TokenStream,
    args: &PluginArgs,
) -> TokenStream {
    let parsed = match parse_body(body) {
        Ok(p) => p,
        Err((msg, span)) => return compile_error(&msg, span),
    };

    let name_lit = match &args.name {
        Some(n) => format!("{n:?}"),
        None => "env!(\"CARGO_PKG_NAME\")".to_owned(),
    };
    let deps_list = args
        .depends_on
        .iter()
        .map(|d| format!("::std::string::String::from({d:?})"))
        .collect::<Vec<_>>()
        .join(", ");

    let guest_methods = render_guest_methods("self", &parsed);

    let mut mod_inner = parsed.cleaned_items;
    let internal_glue: proc_macro2::TokenStream = format!(
        "
        #[doc(hidden)]
        pub struct __AlterbotModPlugin;

        impl ::alterbot::Guest for __AlterbotModPlugin {{
            fn name() -> ::std::string::String {{
                ::std::string::String::from({name_lit})
            }}

            fn depends_on() -> ::std::vec::Vec<::std::string::String> {{
                vec![{deps_list}]
            }}

            {guest_methods}
        }}

        ::alterbot::export!(__AlterbotModPlugin);
        "
    )
    .parse()
    .unwrap_or_default();
    mod_inner.extend(internal_glue);

    let mut out = proc_macro2::TokenStream::new();
    out.extend(header_tokens[..brace_idx].iter().cloned());
    out.extend([TokenTree::Group(Group::new(Delimiter::Brace, mod_inner))]);
    let _ = mod_ident;
    out.into()
}

fn render_guest_methods(qualifier: &str, parsed: &ParsedBody) -> String {
    let mut out = String::new();

    if let Some(commands_fn) = &parsed.commands_fn {
        out.push_str(&format!(
            "fn commands() -> ::std::vec::Vec<::alterbot::plugin::types::PluginCommand> {{ {qualifier}::{commands_fn}() }}\n"
        ));
    }

    if let Some(router_fn) = &parsed.router_fn {
        out.push_str(&format!(
            "fn router() -> ::std::option::Option<::alterbot::axum::Router> {{
                ::alterbot::IntoPluginRouter::into_plugin_router({qualifier}::{router_fn}())
            }}\n"
        ));
    }

    //? always seed the plugin's ipc name and register any #[on_bus] / #[rpc] handlers before running user #[init]
    let mut init_body =
        String::from("::alterbot::ipc::init_plugin_ipc(&<Self as ::alterbot::Guest>::name());\n");

    for handler in &parsed.bus_handlers {
        let fn_name = &handler.fn_name;
        let topic = &handler.channel;
        init_body.push_str(&format!(
            "::alterbot::ipc::bus::subscribe({topic:?}, |payload| {qualifier}::{fn_name}(payload))?;\n"
        ));
    }

    for handler in &parsed.rpc_handlers {
        let fn_name = &handler.fn_name;
        let method = &handler.channel;
        init_body.push_str(&format!(
            "::alterbot::ipc::rpc::register({method:?}, |req| {qualifier}::{fn_name}(req))?;\n"
        ));
    }

    if let Some(init_fn) = &parsed.init_fn {
        init_body.push_str(&format!(
            "::alterbot::IntoPluginResult::into_plugin_result({qualifier}::{init_fn}().await)"
        ));
    } else {
        init_body.push_str("::std::result::Result::Ok(())");
    }

    out.push_str(&format!(
        "async fn init() -> ::std::result::Result<(), ::std::string::String> {{
            {init_body}
        }}\n"
    ));

    if let Some(unload_fn) = &parsed.unload_fn {
        out.push_str(&format!(
            "async fn unload() -> ::std::result::Result<(), ::std::string::String> {{
                ::alterbot::IntoPluginResult::into_plugin_result({qualifier}::{unload_fn}().await)
            }}\n"
        ));
    }

    if parsed.has_raw_handle_event {
        out.push_str(&format!(
            "async fn handle_event(event: ::alterbot::plugin::types::BotEventPayload) -> ::std::result::Result<(), ::std::string::String> {{
                ::alterbot::IntoPluginResult::into_plugin_result({qualifier}::handle_event(event).await)
            }}\n"
        ));
    } else if !parsed.event_handlers.is_empty() {
        let mut arms = String::new();
        for handler in &parsed.event_handlers {
            let fn_name = &handler.fn_name;
            let variant = &handler.variant;
            arms.push_str(&format!(
                "if let ::alterbot::plugin::types::BotEventPayload::{variant}(ref inner) = event {{
                    ::alterbot::IntoPluginResult::into_plugin_result({qualifier}::{fn_name}(inner.clone()).await)?;
                }}\n"
            ));
        }

        out.push_str(&format!(
            "async fn handle_event(event: ::alterbot::plugin::types::BotEventPayload) -> ::std::result::Result<(), ::std::string::String> {{
                {arms}
                ::std::result::Result::Ok(())
            }}\n"
        ));
    }

    out
}

#[allow(clippy::too_many_lines)]
fn parse_body(body: proc_macro2::TokenStream) -> Result<ParsedBody, (String, Span)> {
    let tokens: Vec<TokenTree> = body.into_iter().collect();
    let mut cleaned = Vec::with_capacity(tokens.len());

    let mut init_fn = None;
    let mut unload_fn = None;
    let mut commands_fn = None;
    let mut router_fn = None;
    let mut has_raw_handle_event = false;
    let mut event_handlers = Vec::new();
    let mut bus_handlers = Vec::new();
    let mut rpc_handlers = Vec::new();

    let mut i = 0;
    while i < tokens.len() {
        // collect leading #[...] attributes before the next item
        let mut pending_attrs: Vec<(usize, usize)> = Vec::new();
        let mut scan = i;
        while scan + 1 < tokens.len() {
            if let (TokenTree::Punct(p), TokenTree::Group(g)) = (&tokens[scan], &tokens[scan + 1])
                && p.as_char() == '#'
                && g.delimiter() == Delimiter::Bracket
            {
                pending_attrs.push((scan, scan + 2));
                scan += 2;
            } else {
                break;
            }
        }

        // look ahead for `fn <ident>(<params>)`
        let mut fn_info = None;
        let mut look = scan;
        while look < tokens.len() {
            match &tokens[look] {
                TokenTree::Punct(p) if p.as_char() == ';' => break,
                TokenTree::Group(g) if g.delimiter() == Delimiter::Brace => break,
                TokenTree::Ident(kw) if kw == "fn" => {
                    if let Some(TokenTree::Ident(fn_ident)) = tokens.get(look + 1)
                        && let Some(TokenTree::Group(params_group)) = tokens.get(look + 2)
                        && params_group.delimiter() == Delimiter::Parenthesis
                    {
                        fn_info = Some((fn_ident.clone(), params_group.stream()));
                    }
                    break;
                }
                _ => look += 1,
            }
        }

        let mut consumed_custom_attr = false;
        let mut attr_ranges_to_strip = Vec::new();

        if let Some((fn_ident, params_stream)) = &fn_info {
            let fn_name = fn_ident.to_string();

            for &(attr_start, attr_end) in &pending_attrs {
                let TokenTree::Group(g) = &tokens[attr_start + 1] else {
                    continue;
                };
                let inner: Vec<TokenTree> = g.stream().into_iter().collect();
                let Some(TokenTree::Ident(attr_name)) = inner.first() else {
                    continue;
                };

                match attr_name.to_string().as_str() {
                    "init" => {
                        init_fn = Some(fn_name.clone());
                        attr_ranges_to_strip.push((attr_start, attr_end));
                        consumed_custom_attr = true;
                    }
                    "unload" => {
                        unload_fn = Some(fn_name.clone());
                        attr_ranges_to_strip.push((attr_start, attr_end));
                        consumed_custom_attr = true;
                    }
                    "commands" => {
                        commands_fn = Some(fn_name.clone());
                        attr_ranges_to_strip.push((attr_start, attr_end));
                        consumed_custom_attr = true;
                    }
                    "router" => {
                        router_fn = Some(fn_name.clone());
                        attr_ranges_to_strip.push((attr_start, attr_end));
                        consumed_custom_attr = true;
                    }
                    "on_event" => {
                        let variant = extract_event_variant(params_stream, attr_name.span())?;
                        event_handlers.push(EventHandler {
                            fn_name: fn_name.clone(),
                            variant,
                        });
                        attr_ranges_to_strip.push((attr_start, attr_end));
                        consumed_custom_attr = true;
                    }
                    "on_bus" => {
                        let topic = extract_attr_string(&inner, "on_bus", attr_name.span())?;
                        bus_handlers.push(IpcHandler {
                            fn_name: fn_name.clone(),
                            channel: topic,
                        });
                        attr_ranges_to_strip.push((attr_start, attr_end));
                        consumed_custom_attr = true;
                    }
                    "rpc" => {
                        let method = extract_attr_string(&inner, "rpc", attr_name.span())?;
                        rpc_handlers.push(IpcHandler {
                            fn_name: fn_name.clone(),
                            channel: method,
                        });
                        attr_ranges_to_strip.push((attr_start, attr_end));
                        consumed_custom_attr = true;
                    }
                    _ => {}
                }
            }

            if !consumed_custom_attr {
                match fn_name.as_str() {
                    "init" => init_fn = Some(fn_name),
                    "unload" => unload_fn = Some(fn_name),
                    "commands" => commands_fn = Some(fn_name),
                    "router" => router_fn = Some(fn_name),
                    "handle_event" => has_raw_handle_event = true,
                    _ => {}
                }
            }
        }

        if attr_ranges_to_strip.is_empty() {
            cleaned.push(tokens[i].clone());
            i += 1;
        } else {
            // keep standard attributes while stripping plugin-specific ones
            for &(attr_start, attr_end) in &pending_attrs {
                if !attr_ranges_to_strip.contains(&(attr_start, attr_end)) {
                    cleaned.extend(tokens[attr_start..attr_end].iter().cloned());
                }
            }
            i = scan;
        }
    }

    Ok(ParsedBody {
        cleaned_items: cleaned.into_iter().collect(),
        init_fn,
        unload_fn,
        commands_fn,
        router_fn,
        has_raw_handle_event,
        event_handlers,
        bus_handlers,
        rpc_handlers,
    })
}

//? extracts `"topic"` or `"method"` from `#[on_bus("...")]` / `#[rpc("...")]`
fn extract_attr_string(
    inner: &[TokenTree],
    attr_name: &str,
    span: Span,
) -> Result<String, (String, Span)> {
    let Some(TokenTree::Group(group)) = inner.get(1) else {
        return Err((
            format!("`#[{attr_name}(\"...\")]` requires a string argument"),
            span,
        ));
    };
    if group.delimiter() != Delimiter::Parenthesis {
        return Err((
            format!("`#[{attr_name}(\"...\")]` requires parentheses"),
            group.span(),
        ));
    }
    let args: Vec<TokenTree> = group.stream().into_iter().collect();
    let [TokenTree::Literal(lit)] = args.as_slice() else {
        return Err((
            format!("`#[{attr_name}(\"...\")]` expects a single string literal"),
            group.span(),
        ));
    };
    unescape_str_literal(lit).ok_or_else(|| {
        (
            format!("`#[{attr_name}(\"...\")]` argument must be a string literal"),
            lit.span(),
        )
    })
}

fn extract_event_variant(
    params: &proc_macro2::TokenStream,
    span: Span,
) -> Result<String, (String, Span)> {
    let tokens: Vec<TokenTree> = params.clone().into_iter().collect();
    let colon_pos = tokens
        .iter()
        .position(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ':'))
        .ok_or_else(|| {
            (
                "`#[on_event]` function must take a typed event parameter (e.g. `msg: Box<MessageCreate>`)"
                    .to_owned(),
                span,
            )
        })?;

    // grab the innermost type ident (e.g. `Box<MessageCreate>` -> `MessageCreate`)
    let mut last_ident = None;
    for tok in &tokens[colon_pos + 1..] {
        match tok {
            TokenTree::Ident(id) => last_ident = Some(id.to_string()),
            TokenTree::Punct(p) if p.as_char() == ',' => break,
            _ => {}
        }
    }

    last_ident.ok_or_else(|| {
        (
            "could not determine `BotEventPayload` variant from `#[on_event]` parameter type"
                .to_owned(),
            span,
        )
    })
}

fn parse_plugin_args(attr: proc_macro2::TokenStream) -> Result<PluginArgs, (String, Span)> {
    let tokens: Vec<TokenTree> = attr.into_iter().collect();
    let mut name = None;
    let mut depends_on = Vec::new();
    let mut no_impl = false;
    let mut i = 0;

    while i < tokens.len() {
        let TokenTree::Ident(key) = &tokens[i] else {
            return Err((
                "expected `name`, `depends_on`, or `no_impl`".to_owned(),
                tokens[i].span(),
            ));
        };
        let key_span = key.span();

        if key == "no_impl" {
            no_impl = true;
            i += 1;
            if let Some(TokenTree::Punct(p)) = tokens.get(i)
                && p.as_char() == ','
            {
                i += 1;
            }
            continue;
        }

        match tokens.get(i + 1) {
            Some(TokenTree::Punct(p)) if p.as_char() == '=' => {}
            _ => return Err(("expected `=` after key".to_owned(), key_span)),
        }

        let val = tokens
            .get(i + 2)
            .ok_or_else(|| ("expected value after `=`".to_owned(), key_span))?;

        if key == "name" {
            let TokenTree::Literal(lit) = val else {
                return Err(("`name` must be a string literal".to_owned(), val.span()));
            };
            let parsed = unescape_str_literal(lit)
                .ok_or_else(|| ("`name` must be a string literal".to_owned(), lit.span()))?;
            name = Some(parsed);
        } else if key == "depends_on" {
            let TokenTree::Group(g) = val else {
                return Err((
                    "`depends_on` must be an array `[...]`".to_owned(),
                    val.span(),
                ));
            };
            if g.delimiter() != Delimiter::Bracket {
                return Err((
                    "`depends_on` must use `[...]` brackets".to_owned(),
                    g.span(),
                ));
            }
            for elem in g.stream() {
                match elem {
                    TokenTree::Punct(p) if p.as_char() == ',' => {}
                    TokenTree::Literal(lit) => {
                        let parsed = unescape_str_literal(&lit).ok_or_else(|| {
                            (
                                "`depends_on` entries must be string literals".to_owned(),
                                lit.span(),
                            )
                        })?;
                        depends_on.push(parsed);
                    }
                    other => {
                        return Err((
                            "`depends_on` entries must be string literals".to_owned(),
                            other.span(),
                        ));
                    }
                }
            }
        } else {
            return Err((
                format!("unknown attribute `{key}`; expected `name`, `depends_on`, or `no_impl`"),
                key_span,
            ));
        }

        i += 3;
        if let Some(TokenTree::Punct(p)) = tokens.get(i) {
            if p.as_char() == ',' {
                i += 1;
            } else {
                return Err(("expected `,` between arguments".to_owned(), p.span()));
            }
        }
    }

    Ok(PluginArgs {
        name,
        depends_on,
        no_impl,
    })
}

fn unescape_str_literal(lit: &Literal) -> Option<String> {
    let s = lit.to_string();
    let inner = s.strip_prefix('"')?.strip_suffix('"')?;
    Some(inner.to_owned())
}

fn compile_error(msg: &str, span: Span) -> TokenStream {
    let mut ts = proc_macro2::TokenStream::new();
    ts.extend([
        TokenTree::Punct(Punct::new(':', Spacing::Joint)),
        TokenTree::Punct(Punct::new(':', Spacing::Alone)),
        TokenTree::Ident(Ident::new("core", span)),
        TokenTree::Punct(Punct::new(':', Spacing::Joint)),
        TokenTree::Punct(Punct::new(':', Spacing::Alone)),
        TokenTree::Ident(Ident::new("compile_error", span)),
        TokenTree::Punct(Punct::new('!', Spacing::Alone)),
    ]);
    let mut inner = proc_macro2::TokenStream::new();
    inner.extend([TokenTree::Literal(Literal::string(msg))]);
    let mut group = Group::new(Delimiter::Parenthesis, inner);
    group.set_span(span);
    ts.extend([
        TokenTree::Group(group),
        TokenTree::Punct(Punct::new(';', Spacing::Alone)),
    ]);
    ts.into()
}
