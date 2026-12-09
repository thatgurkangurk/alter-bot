use std::{
    sync::{LazyLock, OnceLock},
    time::{Duration, Instant},
};

use axum::{Json, Router, routing::get};
use serde::Serialize;
use tokio::sync::{Mutex, RwLock};
use twilight_model::id::{Id, marker::GuildMarker};

use crate::web::error::AppResult;

const GUILDS_TTL: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Serialize)]
pub struct GuildItem {
    pub id: String,
    pub name: String,
    pub owner: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct GuildsResponse {
    pub total: usize,
    pub guilds: Vec<GuildItem>,
}

struct CachedGuilds {
    data: GuildsResponse,
    fetched_at: Instant,
}

static GUILDS_CACHE: LazyLock<RwLock<Option<CachedGuilds>>> = LazyLock::new(|| RwLock::new(None));
static REFRESH_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

pub fn router() -> Router {
    Router::new().route("/", get(get_guilds_handler))
}

pub async fn get_guilds_handler() -> AppResult<Json<GuildsResponse>> {
    if let Some(cached) = read_fresh_cache().await {
        return Ok(Json(cached));
    }

    let refresh_lock = REFRESH_LOCK.get_or_init(|| Mutex::new(()));
    let guard = refresh_lock.lock().await;

    if let Some(cached) = read_fresh_cache().await {
        return Ok(Json(cached));
    }

    let fresh = fetch_all_guilds().await?;

    let mut write_guard = GUILDS_CACHE.write().await;
    *write_guard = Some(CachedGuilds {
        data: fresh.clone(),
        fetched_at: Instant::now(),
    });
    drop(write_guard);
    drop(guard);

    Ok(Json(fresh))
}

async fn read_fresh_cache() -> Option<GuildsResponse> {
    let guard = GUILDS_CACHE.read().await;
    guard.as_ref().and_then(|entry| {
        if entry.fetched_at.elapsed() < GUILDS_TTL {
            Some(entry.data.clone())
        } else {
            None
        }
    })
}

async fn fetch_all_guilds() -> AppResult<GuildsResponse> {
    let mut guilds: Vec<GuildItem> = Vec::new();
    let mut after: Option<Id<GuildMarker>> = None;

    loop {
        let mut req = crate::context::http().current_user_guilds().limit(200);

        if let Some(last_id) = after {
            req = req.after(last_id);
        }

        let page = req.await?.model().await?;
        if page.is_empty() {
            break;
        }

        after = page.last().map(|g| g.id);

        for guild in page {
            guilds.push(GuildItem {
                id: guild.id.get().to_string(),
                name: guild.name,
                owner: guild.owner,
            });
        }
    }

    Ok(GuildsResponse {
        total: guilds.len(),
        guilds,
    })
}
