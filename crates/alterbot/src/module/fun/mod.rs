use crate::{
    module::{Module, ModuleCommand, fun::xkcd::xkcd_command},
    register_module,
};
use twilight_http::request::channel::reaction::RequestReactionType;
use twilight_model::{
    channel::message::EmojiReactionType,
    gateway::event::Event,
    id::{Id, marker::EmojiMarker},
};

mod xkcd;

pub struct FunModule;

pub const NAME: &str = "fun";

const BLOCKED_CUSTOM_EMOJI_IDS: &[Id<EmojiMarker>] =
    &[Id::new(1494754728582709338), Id::new(1500871782477856969)];
const BLOCKED_UNICODE_EMOJIS: &[&str] = &["✅", "❌"];

fn is_blocked_emoji(emoji: &EmojiReactionType) -> bool {
    match emoji {
        EmojiReactionType::Unicode { name } => BLOCKED_UNICODE_EMOJIS.contains(&name.as_str()),
        EmojiReactionType::Custom { id, .. } => BLOCKED_CUSTOM_EMOJI_IDS.contains(id),
    }
}

#[async_trait::async_trait]
impl Module for FunModule {
    fn name(&self) -> &'static str {
        NAME
    }

    async fn handle_event(&self, event: &Event) -> anyhow::Result<()> {
        if let Event::ReactionAdd(reaction) = event {
            let Some(author_id) = reaction.message_author_id else {
                return Ok(());
            };

            if reaction.user_id != author_id || !is_blocked_emoji(&reaction.emoji) {
                return Ok(());
            }

            let request_emoji = match &reaction.emoji {
                EmojiReactionType::Custom { id, name, .. } => RequestReactionType::Custom {
                    id: *id,
                    name: name.as_deref(),
                },
                EmojiReactionType::Unicode { name } => RequestReactionType::Unicode { name },
            };

            let delete_reaction = async {
                crate::context::http()
                    .delete_reaction(
                        reaction.channel_id,
                        reaction.message_id,
                        &request_emoji,
                        reaction.user_id,
                    )
                    .await
            };

            let config = crate::context::config();
            let Some(misc) = &config.misc else {
                delete_reaction.await?;
                return Ok(());
            };

            let allowed_roles = misc.self_reaction_roles.as_deref().unwrap_or(&[]);
            let is_blacklist_mode = misc.invert_self_reaction_roles.unwrap_or(false);

            let has_matching_role = reaction.member.as_ref().is_some_and(|member| {
                member
                    .roles
                    .iter()
                    .any(|r| allowed_roles.contains(&r.get()))
            });

            let is_allowed = has_matching_role ^ is_blacklist_mode;

            if !is_allowed {
                delete_reaction.await?;
            }
        }

        Ok(())
    }

    fn commands(&self) -> Vec<ModuleCommand> {
        vec![xkcd_command()]
    }
}

register_module!(FunModule);
