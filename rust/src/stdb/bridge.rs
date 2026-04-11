#[macro_export]
macro_rules! stdb_register_table_callbacks {
    (
        $ctx:expr,
        $tx:expr,
        $table:ident,
        $row_ty:ty,
        $serializer:expr,
        $send_fn:path
    ) => {{
        let insert_tx = $tx.clone();
        $ctx.db()
            .$table()
            .on_insert(move |event: &EventContext, row: &$row_ty| {
                $send_fn(&insert_tx, stringify!($table), "insert", ($serializer)(event, row));
            });

        let update_tx = $tx.clone();
        $ctx.db()
            .$table()
            .on_update(move |event: &EventContext, _old: &$row_ty, new: &$row_ty| {
                $send_fn(&update_tx, stringify!($table), "update", ($serializer)(event, new));
            });

        let delete_tx = $tx.clone();
        $ctx.db()
            .$table()
            .on_delete(move |event: &EventContext, row: &$row_ty| {
                $send_fn(&delete_tx, stringify!($table), "delete", ($serializer)(event, row));
            });
    }};
}

#[macro_export]
macro_rules! stdb_register_table_callbacks_no_update {
    (
        $ctx:expr,
        $tx:expr,
        $table:ident,
        $row_ty:ty,
        $serializer:expr,
        $send_fn:path
    ) => {{
        let insert_tx = $tx.clone();
        $ctx.db()
            .$table()
            .on_insert(move |event: &EventContext, row: &$row_ty| {
                $send_fn(&insert_tx, stringify!($table), "insert", ($serializer)(event, row));
            });

        let delete_tx = $tx.clone();
        $ctx.db()
            .$table()
            .on_delete(move |event: &EventContext, row: &$row_ty| {
                $send_fn(&delete_tx, stringify!($table), "delete", ($serializer)(event, row));
            });
    }};
}
