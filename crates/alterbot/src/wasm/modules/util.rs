use crate::wasm::host::{HostState, alterbot};

impl alterbot::util::sanitise::Host for HostState {
    async fn sanitise_pings(&mut self, input: String) -> String {
        crate::util::sanitise_pings(&input)
    }
}
