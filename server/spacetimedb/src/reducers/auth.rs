use spacetimedb::{ReducerContext, Table};

use crate::reducers::admin::maybe_bootstrap_admin;
use crate::tables::*;
use crate::types::*;

#[spacetimedb::reducer]
pub fn register_or_login(ctx: &ReducerContext, username: String) -> Result<(), String> {
    let connection_id = ctx
        .connection_id()
        .ok_or_else(|| "Login must be called from a client connection.".to_string())?;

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
            username: username.clone(),
        });
        inserted.player_id
    };

    maybe_bootstrap_admin(ctx, player_id, &username);

    if let Some(presence) = ctx.db.player_presence().player_id().find(&player_id) {
        if presence.online && presence.active_connection_id != Some(connection_id) {
            return Err("This account is already online in another client.".to_string());
        }

        ctx.db.player_presence().player_id().update(PlayerPresence {
            online: true,
            instance_id: None,
            active_connection_id: Some(connection_id),
            ..presence
        });
    } else {
        ctx.db.player_presence().insert(PlayerPresence {
            player_id,
            instance_id: None,
            active_connection_id: Some(connection_id),
            online: true,
            position: Vector3::zero(),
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

    let presence = ctx
        .db
        .player_presence()
        .player_id()
        .find(&profile.player_id)
        .ok_or_else(|| "Presence row not found for player.".to_string())?;

    if presence.active_connection_id != ctx.connection_id() {
        return Ok(());
    }

    ctx.db.player_presence().player_id().update(PlayerPresence {
        online: false,
        instance_id: None,
        active_connection_id: None,
        ..presence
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

    ctx.db
        .player_presence()
        .player_id()
        .delete(&profile.player_id);
    ctx.db.player_profile().identity().delete(&ctx.sender());

    Ok(())
}
