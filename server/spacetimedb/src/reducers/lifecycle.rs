use spacetimedb::{ReducerContext, Table};

use crate::tables::*;
use crate::types::*;

const APP_LOBBY_SPACE_KEY: &str = "app_lobby";
const AUTH0_ISSUER: &str = "https://auth.ems-place.com/";
const AUTH0_CLIENT_ID: &str = "xURCnGXJWrcG49JALP836RSpm9m6imEy";

pub(crate) fn now_micros(ctx: &ReducerContext) -> u64 {
    ctx.timestamp.to_micros_since_unix_epoch() as u64
}

pub(crate) fn get_or_create_space_definition(
    ctx: &ReducerContext,
    key: &str,
    kind: SpaceKind,
    display_name: &str,
    scene_path: &str,
) -> u64 {
    let key = key.to_string();
    if let Some(space) = ctx.db.space_definition().key().find(&key) {
        let space_id = space.space_id;
        if space.kind != kind
            || space.display_name != display_name
            || space.scene_path != scene_path
        {
            ctx.db
                .space_definition()
                .space_id()
                .update(SpaceDefinition {
                    kind,
                    display_name: display_name.to_string(),
                    scene_path: scene_path.to_string(),
                    ..space
                });
        }
        space_id
    } else {
        let inserted = ctx.db.space_definition().insert(SpaceDefinition {
            space_id: 0,
            kind,
            key,
            display_name: display_name.to_string(),
            scene_path: scene_path.to_string(),
        });
        inserted.space_id
    }
}

pub(crate) fn get_or_create_app_lobby_instance_id(ctx: &ReducerContext) -> u64 {
    let space_id = get_or_create_space_definition(
        ctx,
        APP_LOBBY_SPACE_KEY,
        SpaceKind::SocialHub,
        "Test Place",
        "res://scenes/test_place.tscn",
    );

    for instance in ctx.db.world_instance().by_space().filter(&space_id) {
        if instance.owner_party_id.is_none()
            && instance.owner_player_id.is_none()
            && instance.parent_instance_id.is_none()
            && instance.lifecycle == InstanceLifecycle::Active
        {
            return instance.instance_id;
        }
    }

    let now = now_micros(ctx);
    let inserted = ctx.db.world_instance().insert(WorldInstance {
        instance_id: 0,
        space_id,
        parent_instance_id: None,
        owner_party_id: None,
        owner_player_id: None,
        lifecycle: InstanceLifecycle::Active,
        created_at_micros: now,
        last_active_at_micros: now,
    });
    inserted.instance_id
}

#[spacetimedb::reducer(init)]
pub fn init(ctx: &ReducerContext) {
    // Seed default spaces and instances used by login flow.
    let _ = get_or_create_app_lobby_instance_id(ctx);
}

#[spacetimedb::reducer(client_connected)]
pub fn identity_connected(ctx: &ReducerContext) -> Result<(), String> {
    let jwt = ctx
        .sender_auth()
        .jwt()
        .ok_or_else(|| "Authentication required".to_string())?;

    if jwt.issuer() != AUTH0_ISSUER {
        return Err("Invalid token issuer".to_string());
    }

    if !jwt.audience().iter().any(|aud| aud == AUTH0_CLIENT_ID) {
        return Err("Invalid token audience".to_string());
    }

    // Connection alone does not imply gameplay login.
    Ok(())
}

#[spacetimedb::reducer(client_disconnected)]
pub fn identity_disconnected(ctx: &ReducerContext) {
    if let Some(profile) = ctx.db.player_profile().identity().find(&ctx.sender()) {
        if let Some(presence) = ctx
            .db
            .player_presence()
            .player_id()
            .find(&profile.player_id)
        {
            if presence.active_connection_id != ctx.connection_id() {
                return;
            }

            ctx.db.player_presence().player_id().update(PlayerPresence {
                online: false,
                instance_id: None,
                active_connection_id: None,
                ..presence
            });
        }
    }
}
