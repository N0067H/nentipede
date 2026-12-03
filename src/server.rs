use rmcp::{
    ServerHandler,
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ContentBlock},
    schemars, tool, tool_handler, tool_router,
};
use serde::Deserialize;

use crate::store::Store;

#[derive(Clone)]
pub struct Server {
    store: Store,
}

#[tool_router]
impl Server {
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    #[tool(description = "Add the current work state to the workspace checkpoint queue.")]
    async fn checkpoint(
        &self,
        Parameters(request): Parameters<CheckpointRequest>,
    ) -> CallToolResult {
        match self.store.checkpoint(&request.context) {
            Ok(()) => CallToolResult::success(vec![ContentBlock::text("OK")]),
            Err(error) => CallToolResult::error(vec![ContentBlock::text(error)]),
        }
    }

    #[tool(description = "Retrieve and remove the oldest pending checkpoint.")]
    async fn resume(&self) -> CallToolResult {
        match self.store.resume() {
            Ok(context) => CallToolResult::success(vec![ContentBlock::text(context)]),
            Err(error) => CallToolResult::error(vec![ContentBlock::text(error)]),
        }
    }
}

#[tool_handler]
impl ServerHandler for Server {}

#[derive(Deserialize, schemars::JsonSchema)]
struct CheckpointRequest {
    context: String,
}
