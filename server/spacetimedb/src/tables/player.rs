use crate::types::Vector3;
use spacetimedb::{ConnectionId, Identity};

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

#[spacetimedb::table(accessor = player_presence, public, index(accessor = by_instance, btree(columns = [instance_id])))]
pub struct PlayerPresence {
    #[primary_key]
    #[index(direct)]
    pub player_id: u64,
    pub instance_id: Option<u64>,
    pub active_connection_id: Option<ConnectionId>,
    pub online: bool,
    pub position: Vector3,
    pub rotation: f32,
}
