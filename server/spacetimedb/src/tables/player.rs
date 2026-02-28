use spacetimedb::Identity;
use crate::types::{ContextKind, Vector2};

#[spacetimedb::table(accessor = player_profile, public)]
pub struct PlayerProfile {
    #[primary_key]
    pub identity: Identity,
    #[unique]
    #[auto_inc]
    pub player_id: u64,
    #[unique]
    pub username: String,
}

#[spacetimedb::table(
    accessor = player_runtime,
    public,
    index(accessor = by_context, btree(columns = [context_kind, context_id]))
)]
pub struct PlayerRuntime {
    #[primary_key]
    #[index(direct)]
    pub player_id: u64,
    pub context_kind: ContextKind,
    pub context_id: u64,
    pub online: bool,
    pub position: Vector2,
    pub rotation: f32
}