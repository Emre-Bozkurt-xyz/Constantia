use crate::module_bindings::*;
use crate::stdb::service::{StdbConfig, StdbServiceCore, load_credentials, save_credentials};
use crate::stdb::types::{
    DbEvent, DbValue, ToDbPayload, payload_to_dictionary, send_connected, send_connection_error,
    send_disconnected, send_reducer_result, send_table_row,
};
use crate::stdb_define_reducers;
use crate::stdb_parse_reducer_arg;
use crate::stdb_register_table_callbacks;
use crate::stdb_register_table_callbacks_no_update;
use godot::builtin::Vector2 as GVector2;
use godot::classes::{INode, Node};
use godot::prelude::*;
use spacetimedb_sdk::{DbContext, Error, Identity, Table, TableWithPrimaryKey};
use std::fmt::Display;
use std::sync::mpsc::Sender;

include!(concat!(env!("OUT_DIR"), "/db_schema_generated.rs"));

const CONFIG: StdbConfig = StdbConfig {
    host: "http://localhost:3000",
    db_name: "constantia-db",
    creds_store: "server",
};

type ModuleVector2 = crate::module_bindings::Vector2;

macro_rules! convert_reducer_arg {
    ($var:ident, String) => {
        $var
    };
    ($var:ident, Vec2) => {
        ModuleVector2 {
            x: $var.x as f32,
            y: $var.y as f32,
        }
    };
    ($var:ident, F64) => {
        $var as f32
    };
}

include!(concat!(env!("OUT_DIR"), "/reducer_registry_generated.rs"));

fn emit_reducer_result<E: Display>(
    tx: &Sender<DbEvent>,
    reducer_name: &'static str,
    result: Result<Result<(), String>, E>,
) {
    let (success, error) = match result {
        Ok(Ok(())) => (true, String::new()),
        Ok(Err(err)) => (false, err),
        Err(err) => (false, err.to_string()),
    };

    send_reducer_result(tx, reducer_name, success, error);
}

fn context_kind_to_str(kind: ContextKind) -> &'static str {
    match kind {
        ContextKind::World => "world",
        ContextKind::App => "app",
    }
}

fn db_u64(key: &str, value: u64) -> (String, DbValue) {
    (key.to_string(), DbValue::I64(u64_to_i64(value)))
}

impl ToDbPayload for PlayerProfile {
    fn to_db_payload(&self) -> Vec<(String, DbValue)> {
        vec![
            (
                "identity".to_string(),
                DbValue::Str(self.identity.to_hex().to_string()),
            ),
            db_u64("player_id", self.player_id),
            ("username".to_string(), DbValue::Str(self.username.clone())),
        ]
    }
}

impl ToDbPayload for PlayerRuntime {
    fn to_db_payload(&self) -> Vec<(String, DbValue)> {
        vec![
            db_u64("player_id", self.player_id),
            ("online".to_string(), DbValue::Bool(self.online)),
            (
                "position".to_string(),
                DbValue::Vec2 {
                    x: self.position.x,
                    y: self.position.y,
                },
            ),
            ("rotation".to_string(), DbValue::F64(self.rotation as f64)),
            (
                "context_kind".to_string(),
                DbValue::Str(context_kind_to_str(self.context_kind).to_string()),
            ),
            db_u64("context_id", self.context_id),
        ]
    }
}

impl ToDbPayload for Party {
    fn to_db_payload(&self) -> Vec<(String, DbValue)> {
        vec![
            db_u64("party_id", self.party_id),
            ("name".to_string(), DbValue::Str(self.name.clone())),
        ]
    }
}

impl ToDbPayload for PartyMember {
    fn to_db_payload(&self) -> Vec<(String, DbValue)> {
        vec![
            db_u64("party_id", self.party_id),
            db_u64("player_id", self.player_id),
        ]
    }
}

impl ToDbPayload for PartyInvitation {
    fn to_db_payload(&self) -> Vec<(String, DbValue)> {
        vec![
            db_u64("invitation_id", self.invitation_id),
            db_u64("party_id", self.party_id),
            db_u64("inviter_id", self.inviter_id),
            db_u64("invitee_id", self.invitee_id),
        ]
    }
}

impl ToDbPayload for Context {
    fn to_db_payload(&self) -> Vec<(String, DbValue)> {
        let mut payload = vec![
            db_u64("context_id", self.context_id),
            (
                "kind".to_string(),
                DbValue::Str(context_kind_to_str(self.kind).to_string()),
            ),
            ("name".to_string(), DbValue::Str(self.name.clone())),
        ];

        if let Some(party_id) = self.party_id {
            payload.push(db_u64("party_id", party_id));
        }

        payload
    }
}

fn username_for_player_id(ctx: &impl RemoteDbContext, player_id: u64) -> String {
    ctx.db()
        .player_profile()
        .player_id()
        .find(&player_id)
        .map(|profile| profile.username)
        .unwrap_or_default()
}

fn serialize_player_runtime(
    ctx: &impl RemoteDbContext,
    runtime: &PlayerRuntime,
) -> Vec<(String, DbValue)> {
    let mut payload = runtime.to_db_payload();
    payload.push((
        "username".to_string(),
        DbValue::Str(username_for_player_id(ctx, runtime.player_id)),
    ));
    payload
}

#[derive(GodotClass)]
#[class(base=Node)]
pub struct DatabaseService {
    base: Base<Node>,
    ctx: Option<DbConnection>,
    core: StdbServiceCore,
}

#[godot_api]
impl INode for DatabaseService {
    fn init(base: Base<Node>) -> Self {
        Self {
            base,
            ctx: None,
            core: StdbServiceCore::new(),
        }
    }

    fn ready(&mut self) {
        self.base_mut().set_process(true);
        godot_print!("DatabaseService ready. Call connect_with_token/connect_with_saved_credentials to connect.");
    }

    fn process(&mut self, _delta: f64) {
        if let Some(ctx) = &self.ctx {
            if let Err(err) = ctx.frame_tick() {
                godot_print!("SpacetimeDB frame tick error: {err}");
            }
        }
        self.drain_events();
    }
}

impl DatabaseService {
    fn build_connection(
        &self,
        host: &str,
        db_name: &str,
        token: Option<String>,
    ) -> Result<DbConnection, String> {
        let creds_store = CONFIG.creds_store;
        let connected_tx = self.core.sender();
        let error_tx = self.core.sender();
        let disconnected_tx = self.core.sender();

        let mut builder = DbConnection::builder()
            .with_confirmed_reads(false)
            .on_connect(move |_ctx: &DbConnection, identity: Identity, token: &str| {
                save_credentials(creds_store, token);
                send_connected(&connected_tx, identity.to_hex().to_string());
            })
            .on_connect_error(move |_ctx: &ErrorContext, err: Error| {
                send_connection_error(&error_tx, err.to_string());
            })
            .on_disconnect(move |_ctx: &ErrorContext, err: Option<Error>| {
                let reason = err
                    .map(|e| e.to_string())
                    .unwrap_or_else(|| "Disconnected".to_string());
                send_disconnected(&disconnected_tx, reason);
            })
            .with_database_name(db_name)
            .with_uri(host);

        if let Some(token) = token {
            builder = builder.with_token(Some(token));
        }

        builder
            .build()
            .map_err(|err| format!("Failed to connect: {err}"))
    }

    fn connect_inner(&mut self, host: String, db_name: String, token: Option<String>) -> bool {
        self.disconnect();
        let ctx = match self.build_connection(host.as_str(), db_name.as_str(), token) {
            Ok(ctx) => ctx,
            Err(err) => {
                send_connection_error(&self.core.sender(), err.clone());
                godot_print!("{err}");
                return false;
            }
        };
        generated_register_callbacks(&ctx, self.core.sender());
        ctx.subscription_builder().subscribe_to_all_tables();
        self.ctx = Some(ctx);
        true
    }

    fn require_connection(&self, reducer: &str) -> Option<&DbConnection> {
        let Some(ctx) = &self.ctx else {
            self.core.emit_error(reducer, "DatabaseService is not ready.".to_string());
            return None;
        };

        if ctx.try_identity().is_none() {
            self.core.emit_error(reducer, "Not connected yet.".to_string());
            return None;
        }

        Some(ctx)
    }

    fn drain_events(&mut self) {
        for event in self.core.drain() {
            match event {
                DbEvent::Connected { identity_hex } => {
                    self.signals().connected().emit(identity_hex.as_str());
                }
                DbEvent::ConnectionError { message } => {
                    self.signals().connection_error().emit(message.as_str());
                }
                DbEvent::Disconnected { reason } => {
                    self.signals().disconnected().emit(reason.as_str());
                }
                DbEvent::ReducerResult {
                    reducer,
                    success,
                    error,
                } => {
                    self.signals()
                        .reducer_result()
                        .emit(reducer.as_str(), success, error.as_str());
                }
                DbEvent::TableRow {
                    table,
                    event,
                    old_payload,
                    new_payload,
                } => {
                    let old_payload_dict = old_payload
                        .as_ref()
                        .map(|p| payload_to_dictionary(p))
                        .unwrap_or_default();
                    let new_payload_dict = new_payload
                        .as_ref()
                        .map(|p| payload_to_dictionary(p))
                        .unwrap_or_default();

                    let payload = if !new_payload_dict.is_empty() {
                        new_payload_dict.clone()
                    } else {
                        old_payload_dict.clone()
                    };

                    let topic = format!("db.{table}.{event}");
                    self.signals().db_event().emit(topic.as_str(), &payload);
                    self.signals().table_row_event().emit(table, event, &payload);
                    self.signals().table_row_change().emit(
                        table,
                        event,
                        &old_payload_dict,
                        &new_payload_dict,
                    );
                }
            }
        }
    }

    fn call_reducer_variants(&mut self, reducer_name: &'static str, values: &[Variant]) -> bool {
        let mut args = Array::<Variant>::new();
        for value in values {
            args.push(value);
        }
        self.call_reducer(GString::from(reducer_name), args)
    }
}

include!(concat!(env!("OUT_DIR"), "/db_godot_api_impl_generated.rs"));

fn u64_to_i64(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

fn variant_to_u64(v: &Variant) -> Option<u64> {
    if let Ok(value) = v.try_to::<i64>() {
        return u64::try_from(value).ok();
    }
    None
}

fn variant_to_string(v: &Variant) -> Option<String> {
    v.try_to::<GString>().ok().map(|s| s.to_string())
}
