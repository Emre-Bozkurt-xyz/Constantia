use godot::prelude::*;
use std::sync::mpsc::Sender;

#[derive(Clone)]
pub enum DbValue {
    Str(String),
    F64(f64),
    I64(i64),
    Bool(bool),
    Vec2 { x: f32, y: f32 },
}

pub trait ToDbPayload {
    fn to_db_payload(&self) -> Vec<(String, DbValue)>;
}

pub enum DbEvent {
    Connected {
        identity_hex: String,
    },
    ConnectionError {
        message: String,
    },
    Disconnected {
        reason: String,
    },
    ReducerResult {
        reducer: String,
        success: bool,
        error: String,
    },
    TableRow {
        table: &'static str,
        event: &'static str,
        old_payload: Option<Vec<(String, DbValue)>>,
        new_payload: Option<Vec<(String, DbValue)>>,
    },
}

pub fn send_reducer_result(
    tx: &Sender<DbEvent>,
    reducer: impl Into<String>,
    success: bool,
    error: String,
) {
    let _ = tx.send(DbEvent::ReducerResult {
        reducer: reducer.into(),
        success,
        error,
    });
}

pub fn send_connected(tx: &Sender<DbEvent>, identity_hex: String) {
    let _ = tx.send(DbEvent::Connected { identity_hex });
}

pub fn send_connection_error(tx: &Sender<DbEvent>, message: String) {
    let _ = tx.send(DbEvent::ConnectionError { message });
}

pub fn send_disconnected(tx: &Sender<DbEvent>, reason: String) {
    let _ = tx.send(DbEvent::Disconnected { reason });
}

pub fn send_table_row(
    tx: &Sender<DbEvent>,
    table: &'static str,
    event: &'static str,
    old_payload: Option<Vec<(String, DbValue)>>,
    new_payload: Option<Vec<(String, DbValue)>>,
) {
    let _ = tx.send(DbEvent::TableRow {
        table,
        event,
        old_payload,
        new_payload,
    });
}

pub fn payload_to_dictionary(payload: &[(String, DbValue)]) -> Dictionary<Variant, Variant> {
    let mut dict = Dictionary::<Variant, Variant>::new();
    for (key, value) in payload {
        match value {
            DbValue::Str(v) => dict.set(key.as_str(), v.as_str()),
            DbValue::F64(v) => dict.set(key.as_str(), *v),
            DbValue::I64(v) => dict.set(key.as_str(), *v),
            DbValue::Bool(v) => dict.set(key.as_str(), *v),
            DbValue::Vec2 { x, y } => {
                dict.set(key.as_str(), Vector2::new(*x as real, *y as real));
            }
        }
    }
    dict
}
