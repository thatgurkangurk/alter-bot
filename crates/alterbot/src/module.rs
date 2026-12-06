pub mod db;
pub mod fun;
pub mod gateway;
pub mod guild;
pub mod misc;
pub mod ping;
pub mod plugins;
pub mod poll;
pub mod quote;
pub mod settings;
pub mod welcome;

use std::{pin::Pin, sync::Arc};

use async_trait::async_trait;
use twilight_model::{
    application::{command::Command, interaction::application_command::CommandData},
    gateway::{event::Event, payload::incoming::InteractionCreate},
    id::{Id, marker::GuildMarker},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandScope {
    Global,
    Guild(Id<GuildMarker>),
}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
pub type CommandFn = Arc<
    dyn Fn(Box<InteractionCreate>, Box<CommandData>) -> BoxFuture<'static, anyhow::Result<()>>
        + Send
        + Sync,
>;

#[derive(Clone)]
pub struct ModuleCommand {
    pub name: Arc<str>,
    pub scope: CommandScope,
    pub builder: Arc<dyn Fn() -> Command + Send + Sync>,
    pub run: CommandFn,
    pub autocomplete: Option<CommandFn>,
}

impl ModuleCommand {
    pub fn new<B, R, Fut>(name: &'static str, scope: CommandScope, builder: B, run: R) -> Self
    where
        B: Fn() -> Command + Send + Sync + 'static,
        R: Fn(Box<InteractionCreate>, Box<CommandData>) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        Self {
            name: Arc::from(name),
            scope,
            builder: Arc::new(builder),
            run: Arc::new(move |i, d| Box::pin(run(i, d))),
            autocomplete: None,
        }
    }

    #[allow(dead_code)]
    pub fn with_autocomplete<A, Fut>(mut self, autocomplete: A) -> Self
    where
        A: Fn(Box<InteractionCreate>, Box<CommandData>) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        self.autocomplete = Some(Arc::new(move |i, d| Box::pin(autocomplete(i, d))));
        self
    }
}

#[async_trait]
pub trait Module: Send + Sync {
    fn name(&self) -> &'static str;

    fn commands(&self) -> Vec<ModuleCommand> {
        Vec::new()
    }

    fn depends_on(&self) -> &'static [&'static str] {
        &[]
    }

    async fn handle_event(&self, _event: &Event) -> anyhow::Result<()> {
        Ok(())
    }

    async fn init(&self) -> anyhow::Result<()> {
        Ok(())
    }
}

pub struct ModuleEntry {
    pub module: &'static (dyn Module + 'static),
}

inventory::collect!(ModuleEntry);

#[macro_export]
macro_rules! register_module {
    ($module:expr) => {
        inventory::submit! {
            $crate::module::ModuleEntry {
                module: &$module
            }
        }
    };
}
