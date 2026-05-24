use crate::types::{InstanceLifecycle, SpaceKind};

#[spacetimedb::table(accessor = space_definition, public)]
pub struct SpaceDefinition {
    #[primary_key]
    #[auto_inc]
    pub space_id: u64,
    pub kind: SpaceKind,
    #[unique]
    pub key: String,
    pub display_name: String,
    pub scene_path: String,
}

#[spacetimedb::table(
    accessor = world_instance,
    public,
    index(accessor = by_space, btree(columns = [space_id])),
    index(accessor = by_owner_party, btree(columns = [owner_party_id])),
    index(accessor = by_owner_player, btree(columns = [owner_player_id]))
)]
pub struct WorldInstance {
    #[primary_key]
    #[auto_inc]
    pub instance_id: u64,
    pub space_id: u64,
    pub parent_instance_id: Option<u64>,
    pub owner_party_id: Option<u64>,
    pub owner_player_id: Option<u64>,
    pub lifecycle: InstanceLifecycle,
    pub created_at_micros: u64,
    pub last_active_at_micros: u64,
}
