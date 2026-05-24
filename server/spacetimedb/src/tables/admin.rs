use crate::types::AdminRole;

#[spacetimedb::table(accessor = admin_grant, public)]
pub struct AdminGrant {
    #[primary_key]
    #[index(direct)]
    pub player_id: u64,
    pub role: AdminRole,
    pub granted_by_player_id: Option<u64>,
    pub created_at_micros: u64,
    pub updated_at_micros: u64,
}
