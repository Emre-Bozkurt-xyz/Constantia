use crate::types::ContextKind;

#[spacetimedb::table(accessor = context, public)]
pub struct Context {
    #[primary_key]
    #[auto_inc]
    pub context_id: u64,
    pub kind: ContextKind,
    #[unique]
    pub name: String,
    pub party_id: Option<u64>,
}
