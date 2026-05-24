use spacetimedb::{ReducerContext, Table};

use crate::reducers::lifecycle::{get_or_create_app_lobby_instance_id, now_micros};
use crate::tables::*;
use crate::types::*;

fn ensure_active_session(ctx: &ReducerContext, presence: &PlayerPresence) -> Result<(), String> {
    if !presence.online || presence.active_connection_id != ctx.connection_id() {
        return Err("This client does not own the active player session.".to_string());
    }

    Ok(())
}

#[spacetimedb::reducer]
pub fn update_transform(
    ctx: &ReducerContext,
    position: Vector3,
    rotation: f32,
) -> Result<(), String> {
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
    ensure_active_session(ctx, &presence)?;

    ctx.db.player_presence().player_id().update(PlayerPresence {
        online: true,
        position,
        rotation,
        ..presence
    });

    Ok(())
}

#[spacetimedb::reducer]
pub fn enter_app_lobby(ctx: &ReducerContext) -> Result<(), String> {
    let instance_id = get_or_create_app_lobby_instance_id(ctx);
    enter_instance(ctx, instance_id)
}

#[spacetimedb::reducer]
pub fn enter_app_lobby_at(
    ctx: &ReducerContext,
    position: Vector3,
    rotation: f32,
) -> Result<(), String> {
    let instance_id = get_or_create_app_lobby_instance_id(ctx);
    enter_instance_at(ctx, instance_id, position, rotation)
}

#[spacetimedb::reducer]
pub fn enter_instance(ctx: &ReducerContext, instance_id: u64) -> Result<(), String> {
    enter_instance_at(ctx, instance_id, Vector3::zero(), 0.0)
}

#[spacetimedb::reducer]
pub fn enter_instance_at(
    ctx: &ReducerContext,
    instance_id: u64,
    position: Vector3,
    rotation: f32,
) -> Result<(), String> {
    let profile = ctx
        .db
        .player_profile()
        .identity()
        .find(&ctx.sender())
        .ok_or_else(|| "Profile not found for identity.".to_string())?;

    let instance = ctx
        .db
        .world_instance()
        .instance_id()
        .find(&instance_id)
        .ok_or_else(|| "Instance not found.".to_string())?;

    if instance.lifecycle != InstanceLifecycle::Active {
        return Err("Instance is not active.".to_string());
    }

    ctx.db.world_instance().instance_id().update(WorldInstance {
        last_active_at_micros: now_micros(ctx),
        ..instance
    });

    let presence = ctx
        .db
        .player_presence()
        .player_id()
        .find(&profile.player_id)
        .ok_or_else(|| "Presence row not found for player.".to_string())?;
    ensure_active_session(ctx, &presence)?;

    ctx.db.player_presence().player_id().update(PlayerPresence {
        instance_id: Some(instance_id),
        online: true,
        active_connection_id: ctx.connection_id(),
        position,
        rotation,
        ..presence
    });

    Ok(())
}

#[spacetimedb::reducer]
pub fn leave_instance(ctx: &ReducerContext) -> Result<(), String> {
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
    ensure_active_session(ctx, &presence)?;

    ctx.db.player_presence().player_id().update(PlayerPresence {
        online: true,
        instance_id: None,
        active_connection_id: ctx.connection_id(),
        ..presence
    });

    Ok(())
}

#[spacetimedb::reducer]
pub fn create_instance(
    ctx: &ReducerContext,
    space_key: String,
    parent_instance_id: u64,
) -> Result<(), String> {
    let profile = ctx
        .db
        .player_profile()
        .identity()
        .find(&ctx.sender())
        .ok_or_else(|| "Profile not found for identity.".to_string())?;

    let space_key = space_key.trim().to_string();
    if space_key.is_empty() {
        return Err("Space key cannot be empty.".to_string());
    }

    let space = ctx
        .db
        .space_definition()
        .key()
        .find(&space_key)
        .ok_or_else(|| format!("Space `{space_key}` not found."))?;

    let parent_instance_id = if parent_instance_id == 0 {
        None
    } else {
        let parent = ctx
            .db
            .world_instance()
            .instance_id()
            .find(&parent_instance_id)
            .ok_or_else(|| "Parent instance not found.".to_string())?;
        if parent.lifecycle != InstanceLifecycle::Active {
            return Err("Parent instance is not active.".to_string());
        }
        Some(parent.instance_id)
    };

    let owner_party_id = ctx
        .db
        .party_member()
        .player_id()
        .find(&profile.player_id)
        .map(|member| member.party_id);
    let owner_player_id = if owner_party_id.is_some() {
        None
    } else {
        Some(profile.player_id)
    };

    let now = now_micros(ctx);
    let inserted = ctx.db.world_instance().insert(WorldInstance {
        instance_id: 0,
        space_id: space.space_id,
        parent_instance_id,
        owner_party_id,
        owner_player_id,
        lifecycle: InstanceLifecycle::Active,
        created_at_micros: now,
        last_active_at_micros: now,
    });

    enter_instance(ctx, inserted.instance_id)
}
