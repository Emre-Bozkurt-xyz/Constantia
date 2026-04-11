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

const CONFIG: StdbConfig = StdbConfig {
    host: "http://localhost:3000",
    db_name: "godot-rust-test",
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

stdb_define_reducers! {
    registry: REDUCER_REGISTRY,
    ctx: DbConnection,
    event: DbEvent,
    emit: emit_reducer_result,
    parse: stdb_parse_reducer_arg,
    convert: convert_reducer_arg,
    [
        register_or_login(username: String),
        logout(),
        remove_account(),
        update_transform(position: Vec2, rotation: F64),
    ]
}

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

fn register_callbacks(ctx: &DbConnection, tx: Sender<DbEvent>) {
    stdb_register_table_callbacks!(
        ctx,
        tx,
        player_profile,
        PlayerProfile,
        |_ctx: &EventContext, row: &PlayerProfile| row.to_db_payload(),
        send_table_row
    );
    stdb_register_table_callbacks!(
        ctx,
        tx,
        player_runtime,
        PlayerRuntime,
        |event: &EventContext, row: &PlayerRuntime| serialize_player_runtime(event, row),
        send_table_row
    );
    stdb_register_table_callbacks!(
        ctx,
        tx,
        party,
        Party,
        |_ctx: &EventContext, row: &Party| row.to_db_payload(),
        send_table_row
    );
    stdb_register_table_callbacks_no_update!(
        ctx,
        tx,
        party_member,
        PartyMember,
        |_ctx: &EventContext, row: &PartyMember| row.to_db_payload(),
        send_table_row
    );
    stdb_register_table_callbacks!(
        ctx,
        tx,
        party_invitation,
        PartyInvitation,
        |_ctx: &EventContext, row: &PartyInvitation| row.to_db_payload(),
        send_table_row
    );
    stdb_register_table_callbacks!(
        ctx,
        tx,
        context,
        Context,
        |_ctx: &EventContext, row: &Context| row.to_db_payload(),
        send_table_row
    );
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

#[godot_api]
impl DatabaseService {
    // -- Connection --------------------------------------------------------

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
                self.core.emit_error("connect", err);
                return false;
            }
        };
        register_callbacks(&ctx, self.core.sender());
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

    #[func]
    fn connect_with_token(&mut self, host: GString, db_name: GString, token: GString) -> bool {
        let mut host = host.to_string().trim().to_string();
        let mut db_name = db_name.to_string().trim().to_string();
        let token = token.to_string().trim().to_string();

        if host.is_empty() {
            host = CONFIG.host.to_string();
        }
        if db_name.is_empty() {
            db_name = CONFIG.db_name.to_string();
        }
        if token.is_empty() {
            self.core
                .emit_error("connect_with_token", "Token is empty.".to_string());
            return false;
        }

        self.connect_inner(host, db_name, Some(token))
    }

    #[func]
    fn connect_with_saved_credentials(&mut self, host: GString, db_name: GString) -> bool {
        let host = host.to_string().trim().to_string();
        let db_name = db_name.to_string().trim().to_string();
        if host.is_empty() {
            self.core.emit_error(
                "connect_with_saved_credentials",
                "Host is empty.".to_string(),
            );
            return false;
        }
        if db_name.is_empty() {
            self.core.emit_error(
                "connect_with_saved_credentials",
                "Database name is empty.".to_string(),
            );
            return false;
        }

        let token = load_credentials(CONFIG.creds_store);
        self.connect_inner(host, db_name, token)
    }

    #[func]
    fn connect_default(&mut self) -> bool {
        self.connect_with_saved_credentials(CONFIG.host.into(), CONFIG.db_name.into())
    }

    #[func]
    fn has_saved_credentials(&self) -> bool {
        load_credentials(CONFIG.creds_store).is_some()
    }

    #[func]
    fn clear_saved_credentials(&self) {
        save_credentials(CONFIG.creds_store, "");
    }

    #[func]
    fn disconnect(&mut self) {
        self.ctx = None;
    }

    #[func]
    fn is_connected(&self) -> bool {
        self.ctx.as_ref().and_then(|ctx| ctx.try_identity()).is_some()
    }

    #[func]
    fn local_identity_hex(&self) -> GString {
        self.ctx
            .as_ref()
            .and_then(|ctx| ctx.try_identity())
            .map(|id| {
                let identity_hex = id.to_hex().to_string();
                GString::from(identity_hex.as_str())
            })
            .unwrap_or_default()
    }

    #[func]
    fn current_profile(&self) -> Dictionary<Variant, Variant> {
        let mut out = Dictionary::<Variant, Variant>::new();
        out.set("exists", false);

        let Some(ctx) = &self.ctx else {
            return out;
        };

        let Some(identity) = ctx.try_identity() else {
            return out;
        };

        if let Some(profile) = ctx.db().player_profile().identity().find(&identity) {
            out.set("exists", true);
            out.set("identity", profile.identity.to_hex().to_string());
            out.set("player_id", u64_to_i64(profile.player_id));
            out.set("username", profile.username);
        }

        out
    }

    #[func]
    fn local_player_id(&self) -> i64 {
        let profile = self.current_profile();
        let exists = profile
            .get("exists")
            .and_then(|v| v.try_to::<bool>().ok())
            .unwrap_or(false);
        if !exists {
            return -1;
        }

        profile
            .get("player_id")
            .and_then(|v| v.try_to::<i64>().ok())
            .unwrap_or(-1)
    }

    #[func]
    fn local_username(&self) -> GString {
        let profile = self.current_profile();
        let exists = profile
            .get("exists")
            .and_then(|v| v.try_to::<bool>().ok())
            .unwrap_or(false);
        if !exists {
            return GString::new();
        }

        profile
            .get("username")
            .and_then(|v| v.try_to::<GString>().ok())
            .unwrap_or_default()
    }

    #[func]
    fn local_runtime(&self) -> Dictionary<Variant, Variant> {
        let mut out = Dictionary::<Variant, Variant>::new();
        let Some(ctx) = &self.ctx else {
            return out;
        };

        let profile = self.current_profile();
        let exists = profile
            .get("exists")
            .and_then(|v| v.try_to::<bool>().ok())
            .unwrap_or(false);
        if !exists {
            return out;
        }

        let player_id = profile
            .get("player_id")
            .and_then(|v| v.try_to::<i64>().ok())
            .unwrap_or(-1);
        if player_id < 0 {
            return out;
        }

        if let Some(runtime) = ctx.db().player_runtime().player_id().find(&(player_id as u64)) {
            let payload = serialize_player_runtime(ctx, &runtime);
            out = payload_to_dictionary(&payload);
        }

        out
    }

    #[func]
    fn get_player_profiles(&self) -> Array<Dictionary<Variant, Variant>> {
        let mut out = Array::<Dictionary<Variant, Variant>>::new();
        let Some(ctx) = &self.ctx else {
            return out;
        };

        for row in ctx.db().player_profile().iter() {
            let payload = row.to_db_payload();
            out.push(&payload_to_dictionary(&payload));
        }
        out
    }

    #[func]
    fn get_player_runtimes(&self) -> Array<Dictionary<Variant, Variant>> {
        let mut out = Array::<Dictionary<Variant, Variant>>::new();
        let Some(ctx) = &self.ctx else {
            return out;
        };

        for row in ctx.db().player_runtime().iter() {
            let payload = serialize_player_runtime(ctx, &row);
            out.push(&payload_to_dictionary(&payload));
        }
        out
    }

    #[func]
    fn get_contexts(&self) -> Array<Dictionary<Variant, Variant>> {
        let mut out = Array::<Dictionary<Variant, Variant>>::new();
        let Some(ctx) = &self.ctx else {
            return out;
        };

        for row in ctx.db().context().iter() {
            let payload = row.to_db_payload();
            out.push(&payload_to_dictionary(&payload));
        }
        out
    }

    #[func]
    fn get_parties(&self) -> Array<Dictionary<Variant, Variant>> {
        let mut out = Array::<Dictionary<Variant, Variant>>::new();
        let Some(ctx) = &self.ctx else {
            return out;
        };

        for row in ctx.db().party().iter() {
            let payload = row.to_db_payload();
            out.push(&payload_to_dictionary(&payload));
        }
        out
    }

    #[func]
    fn get_party_members(&self) -> Array<Dictionary<Variant, Variant>> {
        let mut out = Array::<Dictionary<Variant, Variant>>::new();
        let Some(ctx) = &self.ctx else {
            return out;
        };

        for row in ctx.db().party_member().iter() {
            let payload = row.to_db_payload();
            out.push(&payload_to_dictionary(&payload));
        }
        out
    }

    #[func]
    fn get_party_invitations(&self) -> Array<Dictionary<Variant, Variant>> {
        let mut out = Array::<Dictionary<Variant, Variant>>::new();
        let Some(ctx) = &self.ctx else {
            return out;
        };

        for row in ctx.db().party_invitation().iter() {
            let payload = row.to_db_payload();
            out.push(&payload_to_dictionary(&payload));
        }
        out
    }

    #[func]
    fn get_table_snapshot(&self, table: GString) -> Array<Dictionary<Variant, Variant>> {
        match table.to_string().as_str() {
            "player_profile" => self.get_player_profiles(),
            "player_runtime" => self.get_player_runtimes(),
            "context" => self.get_contexts(),
            "party" => self.get_parties(),
            "party_member" => self.get_party_members(),
            "party_invitation" => self.get_party_invitations(),
            _ => Array::<Dictionary<Variant, Variant>>::new(),
        }
    }

    #[func]
    fn query_table(
        &self,
        table: GString,
        key: GString,
        value: Variant,
    ) -> Array<Dictionary<Variant, Variant>> {
        let mut out = Array::<Dictionary<Variant, Variant>>::new();
        let Some(ctx) = &self.ctx else {
            return out;
        };

        let table = table.to_string();
        let key = key.to_string();

        let mut push_if_match = |payload: Vec<(String, DbValue)>| {
            if payload_matches(&payload, key.as_str(), &value) {
                out.push(&payload_to_dictionary(&payload));
            }
        };

        match table.as_str() {
            "player_profile" => {
                for row in ctx.db().player_profile().iter() {
                    push_if_match(row.to_db_payload());
                }
            }
            "player_runtime" => {
                for row in ctx.db().player_runtime().iter() {
                    push_if_match(serialize_player_runtime(ctx, &row));
                }
            }
            "context" => {
                for row in ctx.db().context().iter() {
                    push_if_match(row.to_db_payload());
                }
            }
            "party" => {
                for row in ctx.db().party().iter() {
                    push_if_match(row.to_db_payload());
                }
            }
            "party_member" => {
                for row in ctx.db().party_member().iter() {
                    push_if_match(row.to_db_payload());
                }
            }
            "party_invitation" => {
                for row in ctx.db().party_invitation().iter() {
                    push_if_match(row.to_db_payload());
                }
            }
            _ => {}
        }

        out
    }

    // -- Event drain -------------------------------------------------------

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
                    payload,
                } => {
                    let payload = payload_to_dictionary(&payload);
                    let topic = format!("db.{table}.{event}");
                    self.signals().db_event().emit(topic.as_str(), &payload);
                    self.signals().table_row_event().emit(table, event, &payload);
                }
            }
        }
    }

    // -- Generic reducer dispatch ------------------------------------------

    fn call_reducer_variants(&mut self, reducer_name: &'static str, values: &[Variant]) -> bool {
        let mut args = Array::<Variant>::new();
        for value in values {
            args.push(value);
        }
        self.call_reducer(GString::from(reducer_name), args)
    }

    #[func]
    fn call_reducer(&mut self, reducer: GString, args: Array<Variant>) -> bool {
        let reducer = reducer.to_string();
        let Some(ctx) = self.require_connection(&reducer) else {
            return false;
        };
        self.core.invoke_reducer(REDUCER_REGISTRY, ctx, &reducer, &args)
    }

    #[func]
    fn reducers_metadata(&self) -> Array<Dictionary<Variant, Variant>> {
        StdbServiceCore::reducers_metadata(REDUCER_REGISTRY)
    }

    // -- Typed callables (project-specific) --------------------------------

    #[func]
    fn login(&mut self, username: GString) -> bool {
        let username = username.to_string().trim().to_string();
        if username.is_empty() {
            self.core.emit_error("register_or_login", "Username is empty.".to_string());
            return false;
        }
        self.call_reducer_variants(
            "register_or_login",
            &[GString::from(username.as_str()).to_variant()],
        )
    }

    #[func]
    fn register_or_login(&mut self, username: GString) -> bool {
        self.call_reducer_variants("register_or_login", &[username.to_variant()])
    }

    #[func]
    fn logout(&mut self) -> bool {
        self.call_reducer_variants("logout", &[])
    }

    #[func]
    fn remove_account(&mut self) -> bool {
        self.call_reducer_variants("remove_account", &[])
    }

    #[func]
    fn update_transform(&mut self, position: GVector2, rotation: f64) -> bool {
        self.call_reducer_variants(
            "update_transform",
            &[position.to_variant(), rotation.to_variant()],
        )
    }

    // -- Signals -----------------------------------------------------------

    #[signal]
    fn db_event(topic: GString, payload: Dictionary<Variant, Variant>);

    #[signal]
    fn reducer_result(reducer: GString, success: bool, error: GString);

    #[signal]
    fn table_row_event(table: GString, event: GString, payload: Dictionary<Variant, Variant>);

    #[signal]
    fn connected(identity_hex: GString);

    #[signal]
    fn connection_error(message: GString);

    #[signal]
    fn disconnected(reason: GString);
}

fn u64_to_i64(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

fn payload_matches(payload: &[(String, DbValue)], key: &str, expected: &Variant) -> bool {
    for (k, v) in payload {
        if k == key {
            return db_value_matches(v, expected);
        }
    }
    false
}

fn db_value_matches(value: &DbValue, expected: &Variant) -> bool {
    match value {
        DbValue::Str(v) => expected
            .try_to::<GString>()
            .map(|s| s.to_string() == *v)
            .unwrap_or(false),
        DbValue::F64(v) => {
            if let Ok(e) = expected.try_to::<f64>() {
                return (e - *v).abs() < 1e-9;
            }
            if let Ok(e) = expected.try_to::<i64>() {
                return ((e as f64) - *v).abs() < 1e-9;
            }
            false
        }
        DbValue::I64(v) => {
            if let Ok(e) = expected.try_to::<i64>() {
                return e == *v;
            }
            if let Ok(e) = expected.try_to::<f64>() {
                return (e - (*v as f64)).abs() < 1e-9;
            }
            false
        }
        DbValue::Bool(v) => expected.try_to::<bool>().map(|b| b == *v).unwrap_or(false),
        DbValue::Vec2 { x, y } => expected
            .try_to::<GVector2>()
            .map(|vec| {
                (vec.x as f32 - *x).abs() < f32::EPSILON && (vec.y as f32 - *y).abs() < f32::EPSILON
            })
            .unwrap_or(false),
    }
}
