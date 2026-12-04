use twilight_http::Client as HttpClient;
use wasmtime::component::ResourceTable;
use wasmtime_wasi::{WasiCtx, WasiCtxBuilder, WasiCtxView, WasiView};

wasmtime::component::bindgen!({
    path: "wit",
    world: "alterbot",
    imports: { default: async },
    exports: { default: async },
});

pub use alterbot::plugin::host::LogLevel;
pub use alterbot::plugin::types::MessageEvent;

pub struct HostState {
    pub module_name: String,
    #[allow(dead_code)]
    pub http: &'static HttpClient,
    wasi: WasiCtx,
    table: ResourceTable,
}

impl HostState {
    pub fn new(module_name: String, http: &'static HttpClient) -> Self {
        let wasi = WasiCtxBuilder::new()
            .inherit_stdout()
            .inherit_stderr()
            .build();

        Self {
            module_name,
            http,
            wasi,
            table: ResourceTable::new(),
        }
    }
}
impl WasiView for HostState {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

impl alterbot::plugin::host::Host for HostState {
    async fn log(&mut self, level: LogLevel, msg: String) {
        match level {
            LogLevel::Debug => tracing::debug!(plugin = %self.module_name, "{msg}"),
            LogLevel::Info => tracing::info!(plugin = %self.module_name, "{msg}"),
            LogLevel::Warn => tracing::warn!(plugin = %self.module_name, "{msg}"),
            LogLevel::Error => tracing::error!(plugin = %self.module_name, "{msg}"),
        }
    }
}

impl alterbot::plugin::types::Host for HostState {}
