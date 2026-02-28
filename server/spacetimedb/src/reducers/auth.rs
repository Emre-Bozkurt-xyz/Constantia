use spacetimedb::{ReducerContext, Table};

use crate::reducers::lifecycle::get_or_create_app_lobby_context_id;
use crate::tables::*;
use crate::types::*;

#[spacetimedb::reducer]
pub fn register_or_login(ctx: &ReducerContext, username: String) -> Result<(), String> {
    let username = username.trim().to_string();
    if username.is_empty() {
        return Err("Username cannot be empty.".to_string());
    }

    if let Some(owner) = ctx.db.player_profile().username().find(&username) {
        if owner.identity != ctx.sender() {
            return Err("Username is already in use.".to_string());
        }
    }

    let player_id = if let Some(profile) = ctx.db.player_profile().identity().find(&ctx.sender()) {
        let player_id = profile.player_id;
        if profile.username != username {
            ctx.db.player_profile().identity().update(PlayerProfile {
                username: username.clone(),
                ..profile
            });
        }
        player_id
    } else {
        let inserted = ctx.db.player_profile().insert(PlayerProfile {
            identity: ctx.sender(),
            player_id: 0,
            username,
        });
        inserted.player_id
    };

    let app_lobby_context_id = get_or_create_app_lobby_context_id(ctx);

    if let Some(runtime) = ctx.db.player_runtime().player_id().find(&player_id) {
        ctx.db.player_runtime().player_id().update(PlayerRuntime {
            online: true,
            context_kind: ContextKind::App,
            context_id: app_lobby_context_id,
            ..runtime
        });
    } else {
        ctx.db.player_runtime().insert(PlayerRuntime {
            player_id,
            context_kind: ContextKind::App,
            context_id: app_lobby_context_id,
            online: true,
            position: Vector2::zero(),
            rotation: 0.0,
        });
    }

    Ok(())
}

#[spacetimedb::reducer]
pub fn logout(ctx: &ReducerContext) -> Result<(), String> {
    let profile = ctx
        .db
        .player_profile()
        .identity()
        .find(&ctx.sender())
        .ok_or_else(|| "Profile not found for identity.".to_string())?;

    let runtime = ctx
        .db
        .player_runtime()
        .player_id()
        .find(&profile.player_id)
        .ok_or_else(|| "Runtime row not found for player.".to_string())?;

    ctx.db.player_runtime().player_id().update(PlayerRuntime {
        online: false,
        ..runtime
    });

    Ok(())
}

#[spacetimedb::reducer]
pub fn remove_account(ctx: &ReducerContext) -> Result<(), String> {
    let profile = ctx
        .db
        .player_profile()
        .identity()
        .find(&ctx.sender())
        .ok_or_else(|| "Profile not found for identity.".to_string())?;

    ctx.db.player_runtime().player_id().delete(&profile.player_id);
    ctx.db.player_profile().identity().delete(&ctx.sender());

    Ok(())
}
