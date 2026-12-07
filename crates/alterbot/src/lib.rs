mod cache;
pub mod consts;
mod context;
mod entity;
mod module;
mod module_manager;
mod plugin;
mod util;
mod web;

use alterconfig::ConfigManager;
use anyhow::Context as _;
use reqwest::ClientBuilder;
use tokio::signal;
use twilight_http::Client as HttpClient;

use crate::module_manager::MANAGER;
pub use context::CTX;

async fn shutdown_signal() -> anyhow::Result<()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};

        let mut sigterm = signal(SignalKind::terminate())?;
        tokio::select! {
            res = signal::ctrl_c() => res?,
            _ = sigterm.recv() => {}
        }
    }

    #[cfg(not(unix))]
    {
        signal::ctrl_c().await?;
    }

    Ok(())
}

pub async fn start_bot(
    config_manager: ConfigManager,
    sync_commands: bool,
    exit_after_sync: bool,
) -> anyhow::Result<()> {
    let config = config_manager.get_sync();

    let http = HttpClient::builder()
        .token(config.bot.token.as_ref().to_string())
        .build();

    let (user, app) = tokio::try_join!(
        async {
            http.current_user()
                .await?
                .model()
                .await
                .map_err(anyhow::Error::from)
        },
        async {
            http.current_user_application()
                .await?
                .model()
                .await
                .map_err(anyhow::Error::from)
        },
    )?;

    tracing::info!(user = %user.name, "logged in successfully");

    let http_client = ClientBuilder::new()
        .build()
        .context("failed to build reqwest client")?;

    context::init_early(app.id, http, config_manager, http_client);
    MANAGER.load_plugins().await?;

    if sync_commands {
        tracing::info!("syncing application commands...");
        MANAGER
            .register_commands()
            .await
            .context("registering commands")?;
        tracing::info!("application commands successfully synced");
    }

    if exit_after_sync {
        tracing::info!("exit requested after sync operations; exiting");
        return anyhow::Ok(());
    }

    tracing::info!("initialising modules...");
    MANAGER.init().await?;

    let rt = tokio::runtime::Handle::current();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            if trimmed.eq_ignore_ascii_case("r") {
                tracing::info!("reloading plugins...");
                match rt.block_on(MANAGER.reload()) {
                    Ok(files) => tracing::info!(?files, count = files.len(), "plugins reloaded"),
                    Err(err) => tracing::error!(error = %err, "failed to reload plugins"),
                }
            } else {
                let input = line.trim_end_matches(['\r', '\n']).to_string();
                rt.block_on(MANAGER.dispatch_stdin(input));
            }
        }
    });

    shutdown_signal().await?;
    tracing::info!("shutting down...");

    anyhow::Ok(())
}
