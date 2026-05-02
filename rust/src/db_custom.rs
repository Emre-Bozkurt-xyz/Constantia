use crate::db::DatabaseService;
use godot::prelude::*;

impl DatabaseService {
    // Extension point for project-specific query helpers that do not map
    // cleanly to generated table/key lookups.
    pub(crate) fn query_table_custom(
        &self,
        _table: &str,
        _key: &str,
        _value: &Variant,
    ) -> Array<Dictionary<Variant, Variant>> {
        Array::<Dictionary<Variant, Variant>>::new()
    }
}
