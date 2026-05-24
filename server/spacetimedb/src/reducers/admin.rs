use spacetimedb::{ReducerContext, Table};

use crate::reducers::lifecycle::now_micros;
use crate::tables::*;
use crate::types::*;

const BOOTSTRAP_ADMIN_USERNAMES: &[&str] = &["admin"];

pub(crate) fn maybe_bootstrap_admin(ctx: &ReducerContext, player_id: u64, username: &str) {
    if ctx.db.admin_grant().iter().next().is_some() {
        return;
    }

    if !BOOTSTRAP_ADMIN_USERNAMES
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(username))
    {
        return;
    }

    let now = now_micros(ctx);
    ctx.db.admin_grant().insert(AdminGrant {
        player_id,
        role: AdminRole::Owner,
        granted_by_player_id: None,
        created_at_micros: now,
        updated_at_micros: now,
    });
}

#[spacetimedb::reducer]
pub fn upsert_space_definition(
    ctx: &ReducerContext,
    key: String,
    kind: String,
    display_name: String,
    scene_path: String,
) -> Result<(), String> {
    require_admin_at_least(ctx, AdminRole::Developer)?;

    let key = normalize_key(key)?;
    let display_name = normalize_required("Display name", display_name)?;
    let scene_path = normalize_required("Scene path", scene_path)?;
    let kind = parse_space_kind(&kind)?;

    if let Some(existing) = ctx.db.space_definition().key().find(&key) {
        ctx.db
            .space_definition()
            .space_id()
            .update(SpaceDefinition {
                kind,
                display_name,
                scene_path,
                ..existing
            });
    } else {
        ctx.db.space_definition().insert(SpaceDefinition {
            space_id: 0,
            kind,
            key,
            display_name,
            scene_path,
        });
    }

    Ok(())
}

#[spacetimedb::reducer]
pub fn delete_space_definition(ctx: &ReducerContext, key: String) -> Result<(), String> {
    require_admin_at_least(ctx, AdminRole::Owner)?;

    let key = normalize_key(key)?;
    let space = ctx
        .db
        .space_definition()
        .key()
        .find(&key)
        .ok_or_else(|| format!("Space `{key}` not found."))?;

    if ctx
        .db
        .world_instance()
        .by_space()
        .filter(&space.space_id)
        .next()
        .is_some()
    {
        return Err("Cannot delete a space while world instances reference it.".to_string());
    }

    ctx.db.space_definition().space_id().delete(&space.space_id);
    Ok(())
}

#[spacetimedb::reducer]
pub fn grant_admin(ctx: &ReducerContext, username: String, role: String) -> Result<(), String> {
    let actor = require_admin_at_least(ctx, AdminRole::Owner)?;
    let role = parse_admin_role(&role)?;
    let username = normalize_username(username)?;
    let target = ctx
        .db
        .player_profile()
        .username()
        .find(&username)
        .ok_or_else(|| format!("Player `{username}` not found."))?;

    let now = now_micros(ctx);
    if let Some(existing) = ctx.db.admin_grant().player_id().find(&target.player_id) {
        ctx.db.admin_grant().player_id().update(AdminGrant {
            role,
            granted_by_player_id: Some(actor.player_id),
            updated_at_micros: now,
            ..existing
        });
    } else {
        ctx.db.admin_grant().insert(AdminGrant {
            player_id: target.player_id,
            role,
            granted_by_player_id: Some(actor.player_id),
            created_at_micros: now,
            updated_at_micros: now,
        });
    }

    Ok(())
}

#[spacetimedb::reducer]
pub fn revoke_admin(ctx: &ReducerContext, username: String) -> Result<(), String> {
    let actor = require_admin_at_least(ctx, AdminRole::Owner)?;
    let username = normalize_username(username)?;
    let target = ctx
        .db
        .player_profile()
        .username()
        .find(&username)
        .ok_or_else(|| format!("Player `{username}` not found."))?;

    let Some(grant) = ctx.db.admin_grant().player_id().find(&target.player_id) else {
        return Ok(());
    };

    if grant.role == AdminRole::Owner {
        let owner_count = ctx
            .db
            .admin_grant()
            .iter()
            .filter(|row| row.role == AdminRole::Owner)
            .count();
        if owner_count <= 1 {
            return Err("Cannot revoke the last owner admin.".to_string());
        }
    }

    if target.player_id == actor.player_id && grant.role == AdminRole::Owner {
        return Err("Owners cannot revoke their own owner grant.".to_string());
    }

    ctx.db.admin_grant().player_id().delete(&target.player_id);
    Ok(())
}

fn require_admin_at_least(
    ctx: &ReducerContext,
    minimum_role: AdminRole,
) -> Result<PlayerProfile, String> {
    let profile = ctx
        .db
        .player_profile()
        .identity()
        .find(&ctx.sender())
        .ok_or_else(|| "Profile not found for identity.".to_string())?;

    let grant = ctx
        .db
        .admin_grant()
        .player_id()
        .find(&profile.player_id)
        .ok_or_else(|| "Admin access required.".to_string())?;

    if admin_role_rank(&grant.role) < admin_role_rank(&minimum_role) {
        return Err(format!("{minimum_role:?} admin access required."));
    }

    Ok(profile)
}

fn admin_role_rank(role: &AdminRole) -> u8 {
    match role {
        AdminRole::Moderator => 1,
        AdminRole::Developer => 2,
        AdminRole::Owner => 3,
    }
}

fn normalize_username(username: String) -> Result<String, String> {
    let username = username.trim().to_string();
    if username.is_empty() {
        return Err("Username cannot be empty.".to_string());
    }
    Ok(username)
}

fn parse_admin_role(role: &str) -> Result<AdminRole, String> {
    match role.trim().to_lowercase().as_str() {
        "owner" => Ok(AdminRole::Owner),
        "developer" | "dev" => Ok(AdminRole::Developer),
        "moderator" | "mod" => Ok(AdminRole::Moderator),
        _ => Err("Role must be one of: owner, developer, moderator.".to_string()),
    }
}

fn parse_space_kind(kind: &str) -> Result<SpaceKind, String> {
    match kind.trim().to_lowercase().as_str() {
        "app" => Ok(SpaceKind::App),
        "socialhub" | "social_hub" | "social hub" => Ok(SpaceKind::SocialHub),
        "dungeon" => Ok(SpaceKind::Dungeon),
        "dungeonfloor" | "dungeon_floor" | "dungeon floor" => Ok(SpaceKind::DungeonFloor),
        "minigame" | "mini_game" | "mini game" => Ok(SpaceKind::Minigame),
        _ => Err(
            "Space kind must be one of: App, SocialHub, Dungeon, DungeonFloor, Minigame."
                .to_string(),
        ),
    }
}

fn normalize_key(key: String) -> Result<String, String> {
    let key = key.trim().to_lowercase();
    if key.is_empty() {
        return Err("Key cannot be empty.".to_string());
    }
    if !key
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    {
        return Err(
            "Key may only contain lowercase letters, numbers, underscores, and dashes.".to_string(),
        );
    }
    Ok(key)
}

fn normalize_required(label: &str, value: String) -> Result<String, String> {
    let value = value.trim().to_string();
    if value.is_empty() {
        return Err(format!("{label} cannot be empty."));
    }
    Ok(value)
}
