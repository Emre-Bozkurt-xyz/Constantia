use crate::module_bindings::*;
use crate::stdb::service::{StdbConfig, StdbServiceCore, load_credentials, save_credentials};
use crate::stdb::types::{
    DbEvent, DbValue, ToDbPayload, payload_to_dictionary, send_connected, send_connection_error,
    send_disconnected, send_reducer_result, send_subscription_applied, send_subscription_ended,
    send_subscription_error, send_table_row,
};
use crate::stdb_define_reducers;
use crate::stdb_parse_reducer_arg;
use crate::stdb_register_table_callbacks;
use crate::stdb_register_table_callbacks_no_update;
use godot::builtin::Vector3 as GVector3;
use godot::classes::{INode, Node};
use godot::prelude::*;
use spacetimedb_sdk::{
    DbContext, Error, Identity, SubscriptionHandle as StdbSubscriptionHandle, Table,
    TableWithPrimaryKey,
};
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::mpsc::Sender;

include!(concat!(env!("OUT_DIR"), "/db_schema_generated.rs"));

const CONFIG: StdbConfig = StdbConfig {
    host: "http://localhost:3000",
    db_name: "constantia-db",
    creds_store: "server",
};

type ModuleVector3 = crate::module_bindings::Vector3;

macro_rules! convert_reducer_arg {
    ($var:ident, String) => {
        $var
    };
    ($var:ident, U64) => {
        $var
    };
    ($var:ident, Vec3) => {
        ModuleVector3 {
            x: $var.x as f32,
            y: $var.y as f32,
            z: $var.z as f32,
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

fn db_u64(key: &str, value: u64) -> (String, DbValue) {
    (key.to_string(), DbValue::I64(u64_to_i64(value)))
}

impl ToDbPayload for AdminGrant {
    fn to_db_payload(&self) -> Vec<(String, DbValue)> {
        let mut payload = vec![
            db_u64("player_id", self.player_id),
            ("role".to_string(), DbValue::Str(format!("{:?}", self.role))),
            db_u64("created_at_micros", self.created_at_micros),
            db_u64("updated_at_micros", self.updated_at_micros),
        ];

        if let Some(granted_by_player_id) = self.granted_by_player_id {
            payload.push(db_u64("granted_by_player_id", granted_by_player_id));
        }

        payload
    }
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

impl ToDbPayload for PlayerPresence {
    fn to_db_payload(&self) -> Vec<(String, DbValue)> {
        let mut payload = vec![
            db_u64("player_id", self.player_id),
            ("online".to_string(), DbValue::Bool(self.online)),
            (
                "position".to_string(),
                DbValue::Vec3 {
                    x: self.position.x,
                    y: self.position.y,
                    z: self.position.z,
                },
            ),
            ("rotation".to_string(), DbValue::F64(self.rotation as f64)),
        ];

        if let Some(instance_id) = self.instance_id {
            payload.push(db_u64("instance_id", instance_id));
        }

        payload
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

impl ToDbPayload for SpaceDefinition {
    fn to_db_payload(&self) -> Vec<(String, DbValue)> {
        vec![
            db_u64("space_id", self.space_id),
            ("kind".to_string(), DbValue::Str(format!("{:?}", self.kind))),
            ("key".to_string(), DbValue::Str(self.key.clone())),
            (
                "display_name".to_string(),
                DbValue::Str(self.display_name.clone()),
            ),
            (
                "scene_path".to_string(),
                DbValue::Str(self.scene_path.clone()),
            ),
        ]
    }
}

impl ToDbPayload for WorldInstance {
    fn to_db_payload(&self) -> Vec<(String, DbValue)> {
        let mut payload = vec![
            db_u64("instance_id", self.instance_id),
            db_u64("space_id", self.space_id),
            (
                "lifecycle".to_string(),
                DbValue::Str(format!("{:?}", self.lifecycle)),
            ),
            db_u64("created_at_micros", self.created_at_micros),
            db_u64("last_active_at_micros", self.last_active_at_micros),
        ];

        if let Some(parent_instance_id) = self.parent_instance_id {
            payload.push(db_u64("parent_instance_id", parent_instance_id));
        }
        if let Some(owner_party_id) = self.owner_party_id {
            payload.push(db_u64("owner_party_id", owner_party_id));
        }
        if let Some(owner_player_id) = self.owner_player_id {
            payload.push(db_u64("owner_player_id", owner_player_id));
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

fn serialize_player_presence(
    ctx: &impl RemoteDbContext,
    presence: &PlayerPresence,
) -> Vec<(String, DbValue)> {
    let mut payload = presence.to_db_payload();
    payload.push((
        "username".to_string(),
        DbValue::Str(username_for_player_id(ctx, presence.player_id)),
    ));
    payload
}

#[derive(GodotClass)]
#[class(base=Node)]
pub struct DatabaseService {
    base: Base<Node>,
    ctx: Option<DbConnection>,
    core: StdbServiceCore,
    subscriptions: HashMap<String, SubscriptionHandle>,
}

#[godot_api]
impl INode for DatabaseService {
    fn init(base: Base<Node>) -> Self {
        Self {
            base,
            ctx: None,
            core: StdbServiceCore::new(),
            subscriptions: HashMap::new(),
        }
    }

    fn ready(&mut self) {
        self.base_mut().set_process(true);
        godot_print!(
            "DatabaseService ready. Call connect_with_token/connect_with_saved_credentials to connect."
        );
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
            .on_connect(
                move |_ctx: &DbConnection, identity: Identity, token: &str| {
                    save_credentials(creds_store, token);
                    send_connected(&connected_tx, identity.to_hex().to_string());
                },
            )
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
        self.ctx = Some(ctx);
        self.subscribe_global_slot();
        true
    }

    pub(crate) fn subscribe_global_slot(&mut self) -> bool {
        self.subscribe_slot_queries(
            "global",
            vec![
                "SELECT * FROM admin_grant".to_string(),
                "SELECT * FROM player_profile".to_string(),
                "SELECT * FROM player_presence".to_string(),
                "SELECT * FROM party".to_string(),
                "SELECT * FROM party_member".to_string(),
                "SELECT * FROM party_invitation".to_string(),
                "SELECT * FROM space_definition".to_string(),
                "SELECT * FROM world_instance".to_string(),
                "SELECT * FROM quest".to_string(),
                "SELECT * FROM goal".to_string(),
                "SELECT * FROM goal_instance".to_string(),
                "SELECT * FROM quest_challenger".to_string(),
            ],
        )
    }

    pub(crate) fn subscribe_instance_slot(&mut self, slot: &str, instance_id: u64) -> bool {
        self.subscribe_slot_queries(
            slot,
            vec![
                format!("SELECT * FROM player_presence WHERE instance_id = {instance_id}"),
                format!("SELECT * FROM world_instance WHERE instance_id = {instance_id}"),
            ],
        )
    }

    pub(crate) fn subscribe_slot_queries(&mut self, slot: &str, queries: Vec<String>) -> bool {
        if queries.is_empty() {
            send_subscription_error(
                &self.core.sender(),
                slot.to_string(),
                "Subscription has no queries.".to_string(),
            );
            return false;
        }

        let old_handle = self.subscriptions.remove(slot);

        let Some(ctx) = self.ctx.as_ref() else {
            send_subscription_error(
                &self.core.sender(),
                slot.to_string(),
                "DatabaseService is not connected.".to_string(),
            );
            return false;
        };

        let applied_tx = self.core.sender();
        let applied_slot = slot.to_string();
        let error_tx = self.core.sender();
        let error_slot = slot.to_string();
        let handle = ctx
            .subscription_builder()
            .on_applied(move |_ctx| {
                send_subscription_applied(&applied_tx, applied_slot);
            })
            .on_error(move |_ctx, err| {
                send_subscription_error(&error_tx, error_slot, err.to_string());
            })
            .subscribe(queries);

        self.subscriptions.insert(slot.to_string(), handle);
        if let Some(old_handle) = old_handle {
            let _ = self.unsubscribe_handle(slot, old_handle);
        }
        true
    }

    pub(crate) fn unsubscribe_slot_internal(&mut self, slot: &str) -> bool {
        let Some(handle) = self.subscriptions.remove(slot) else {
            return true;
        };

        self.unsubscribe_handle(slot, handle)
    }

    fn unsubscribe_handle(&self, slot: &str, handle: SubscriptionHandle) -> bool {
        let ended_tx = self.core.sender();
        let ended_slot = slot.to_string();
        match handle.unsubscribe_then(Box::new(move |_ctx| {
            send_subscription_ended(&ended_tx, ended_slot);
        })) {
            Ok(()) => true,
            Err(err) => {
                send_subscription_error(&self.core.sender(), slot.to_string(), err.to_string());
                false
            }
        }
    }

    pub(crate) fn unsubscribe_all_slots(&mut self) -> bool {
        let slots = self.subscriptions.keys().cloned().collect::<Vec<_>>();
        let mut ok = true;
        for slot in slots {
            ok = self.unsubscribe_slot_internal(slot.as_str()) && ok;
        }
        ok
    }

    fn require_connection(&self, reducer: &str) -> Option<&DbConnection> {
        let Some(ctx) = &self.ctx else {
            self.core
                .emit_error(reducer, "DatabaseService is not ready.".to_string());
            return None;
        };

        if ctx.try_identity().is_none() {
            self.core
                .emit_error(reducer, "Not connected yet.".to_string());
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
                DbEvent::SubscriptionApplied { slot } => {
                    self.signals().subscription_applied().emit(slot.as_str());
                }
                DbEvent::SubscriptionEnded { slot } => {
                    self.signals().subscription_ended().emit(slot.as_str());
                }
                DbEvent::SubscriptionError { slot, error } => {
                    self.signals()
                        .subscription_error()
                        .emit(slot.as_str(), error.as_str());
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
                    self.signals()
                        .table_row_event()
                        .emit(table, event, &payload);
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
