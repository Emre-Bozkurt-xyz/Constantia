use spacetimedb::{ReducerContext, Table};

use crate::tables::*;
use crate::types::*;

const APP_LOBBY_CONTEXT_NAME: &str = "app_lobby";

pub(crate) fn get_or_create_app_lobby_context_id(ctx: &ReducerContext) -> u64 {
    let app_lobby_name = APP_LOBBY_CONTEXT_NAME.to_string();
    if let Some(context) = ctx.db.context().name().find(&app_lobby_name) {
        context.context_id
    } else {
        let inserted = ctx.db.context().insert(Context {
            context_id: 0,
            kind: ContextKind::App,
            name: app_lobby_name,
            party_id: None,
        });
        inserted.context_id
    }
}

#[spacetimedb::reducer(init)]
pub fn init(ctx: &ReducerContext) {
    // Seed default contexts used by login flow.
    let _ = get_or_create_app_lobby_context_id(ctx);
}

#[spacetimedb::reducer(client_connected)]
pub fn identity_connected(_ctx: &ReducerContext) {
    // Connection alone does not imply gameplay login.
}

#[spacetimedb::reducer(client_disconnected)]
pub fn identity_disconnected(ctx: &ReducerContext) {
    if let Some(profile) = ctx.db.player_profile().identity().find(&ctx.sender()) {
        if let Some(runtime) = ctx.db.player_runtime().player_id().find(&profile.player_id) {
            ctx.db.player_runtime().player_id().update(PlayerRuntime {
                online: false,
                ..runtime
            });
        }
    }
}
