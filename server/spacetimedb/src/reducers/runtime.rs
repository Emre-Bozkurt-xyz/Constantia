use spacetimedb::ReducerContext;

use crate::tables::*;
use crate::types::*;

#[spacetimedb::reducer]
pub fn update_transform(
    ctx: &ReducerContext,
    position: Vector2,
    rotation: f32,
) -> Result<(), String> {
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
        online: true,
        position,
        rotation,
        ..runtime
    });

    Ok(())
}
