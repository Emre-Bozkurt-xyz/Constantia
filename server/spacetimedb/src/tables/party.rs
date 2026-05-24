#[spacetimedb::table(accessor = party, public)]
pub struct Party {
    #[primary_key]
    #[auto_inc]
    pub party_id: u64,
    pub name: String,
}

#[spacetimedb::table(accessor = party_member, public, index(accessor = by_party, btree(columns = [party_id])))]
pub struct PartyMember {
    pub party_id: u64,
    #[unique]
    pub player_id: u64,
}

#[spacetimedb::table(accessor = party_invitation, public, index(accessor = by_invitee, btree(columns = [invitee_id])))]
pub struct PartyInvitation {
    #[primary_key]
    #[auto_inc]
    pub invitation_id: u64,
    pub party_id: u64,
    pub inviter_id: u64,
    pub invitee_id: u64,
}
