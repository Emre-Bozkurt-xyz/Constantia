// -- Connection --------------------------------------------------------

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
            send_connection_error(
                &self.core.sender(),
                "connect_with_token: Token is empty.".to_string(),
            );
            return false;
        }

        self.connect_inner(host, db_name, Some(token))
    }

    #[func]
    fn connect_with_saved_credentials(&mut self, host: GString, db_name: GString) -> bool {
        let mut host = host.to_string().trim().to_string();
        let mut db_name = db_name.to_string().trim().to_string();
        if host.is_empty() {
            host = CONFIG.host.to_string();
        }
        if db_name.is_empty() {
            db_name = CONFIG.db_name.to_string();
        }

        let token = load_credentials(CONFIG.creds_store);
        self.connect_inner(host, db_name, token)
    }

    #[func]
    fn connect_default(&mut self) -> bool {
        self.connect_with_saved_credentials(CONFIG.host.into(), CONFIG.db_name.into())
    }

    #[func]
    fn default_host(&self) -> GString {
        CONFIG.host.into()
    }

    #[func]
    fn default_db_name(&self) -> GString {
        CONFIG.db_name.into()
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
        self.unsubscribe_all_slots();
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

        if let Some(presence) = ctx.db().player_presence().player_id().find(&(player_id as u64)) {
            let payload = serialize_player_presence(ctx, &presence);
            out = payload_to_dictionary(&payload);
        }

        out
    }

    #[func]
    fn local_presence(&self) -> Dictionary<Variant, Variant> {
        self.local_runtime()
    }

    #[func]
    fn profile_by_identity(&self, identity_hex: GString) -> Dictionary<Variant, Variant> {
        let mut out = Dictionary::<Variant, Variant>::new();
        out.set("exists", false);

        let Some(ctx) = &self.ctx else {
            return out;
        };

        let wanted = identity_hex.to_string().trim().to_lowercase();
        if wanted.is_empty() {
            return out;
        }

        for row in ctx.db().player_profile().iter() {
            if row.identity.to_hex().to_string().to_lowercase() == wanted {
                out = payload_to_dictionary(&row.to_db_payload());
                out.set("exists", true);
                break;
            }
        }

        out
    }

    #[func]
    fn runtime_by_player_id(&self, player_id: i64) -> Dictionary<Variant, Variant> {
        let mut out = Dictionary::<Variant, Variant>::new();
        if player_id < 0 {
            return out;
        }

        let Some(ctx) = &self.ctx else {
            return out;
        };

        if let Some(presence) = ctx.db().player_presence().player_id().find(&(player_id as u64)) {
            out = payload_to_dictionary(&serialize_player_presence(ctx, &presence));
        }

        out
    }

    #[func]
    fn presence_by_player_id(&self, player_id: i64) -> Dictionary<Variant, Variant> {
        self.runtime_by_player_id(player_id)
    }

    #[func]
    fn party_members_by_party_id(&self, party_id: i64) -> Array<Dictionary<Variant, Variant>> {
        let mut out = Array::<Dictionary<Variant, Variant>>::new();
        if party_id < 0 {
            return out;
        }

        let Some(ctx) = &self.ctx else {
            return out;
        };

        for row in ctx.db().party_member().iter() {
            if row.party_id == party_id as u64 {
                out.push(&payload_to_dictionary(&row.to_db_payload()));
            }
        }

        out
    }

    #[func]
    fn invitations_by_invitee_id(&self, invitee_id: i64) -> Array<Dictionary<Variant, Variant>> {
        let mut out = Array::<Dictionary<Variant, Variant>>::new();
        if invitee_id < 0 {
            return out;
        }

        let Some(ctx) = &self.ctx else {
            return out;
        };

        for row in ctx.db().party_invitation().iter() {
            if row.invitee_id == invitee_id as u64 {
                out.push(&payload_to_dictionary(&row.to_db_payload()));
            }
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

        for row in ctx.db().player_presence().iter() {
            let payload = serialize_player_presence(ctx, &row);
            out.push(&payload_to_dictionary(&payload));
        }
        out
    }

    #[func]
    fn get_player_presences(&self) -> Array<Dictionary<Variant, Variant>> {
        self.get_player_runtimes()
    }

    #[func]
    fn get_contexts(&self) -> Array<Dictionary<Variant, Variant>> {
        self.get_space_definitions()
    }

    #[func]
    fn get_space_definitions(&self) -> Array<Dictionary<Variant, Variant>> {
        let mut out = Array::<Dictionary<Variant, Variant>>::new();
        let Some(ctx) = &self.ctx else {
            return out;
        };

        for row in ctx.db().space_definition().iter() {
            let payload = row.to_db_payload();
            out.push(&payload_to_dictionary(&payload));
        }
        out
    }

    #[func]
    fn get_world_instances(&self) -> Array<Dictionary<Variant, Variant>> {
        let mut out = Array::<Dictionary<Variant, Variant>>::new();
        let Some(ctx) = &self.ctx else {
            return out;
        };

        for row in ctx.db().world_instance().iter() {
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
        generated_get_table_snapshot(self, table.to_string().as_str())
    }

    #[func]
    fn query_table(
        &self,
        table: GString,
        key: GString,
        value: Variant,
    ) -> Array<Dictionary<Variant, Variant>> {
        let table = table.to_string();
        let key = key.to_string();
        let out = generated_query_table(self, table.as_str(), key.as_str(), &value);
        if !out.is_empty() {
            return out;
        }

        self.query_table_custom(table.as_str(), key.as_str(), &value)
    }

    // -- Generic reducer dispatch ------------------------------------------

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

    #[func]
    fn schema_tables(&self) -> Array<GString> {
        let mut out = Array::<GString>::new();
        for table in TABLE_NAMES {
            out.push(&GString::from(*table));
        }
        out
    }

    #[func]
    fn schema_reducers(&self) -> Array<GString> {
        let mut out = Array::<GString>::new();
        for reducer in REDUCER_NAMES {
            out.push(&GString::from(*reducer));
        }
        out
    }

    #[func]
    fn schema_unique_keys(&self, table: GString) -> Array<GString> {
        let mut out = Array::<GString>::new();
        let table = table.to_string();
        for (name, keys) in TABLE_UNIQUE_KEYS {
            if *name == table.as_str() {
                for key in *keys {
                    out.push(&GString::from(*key));
                }
                break;
            }
        }
        out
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
    fn update_transform(&mut self, position: GVector3, rotation: f64) -> bool {
        self.call_reducer_variants(
            "update_transform",
            &[position.to_variant(), rotation.to_variant()],
        )
    }

    #[func]
    fn enter_app_lobby(&mut self) -> bool {
        self.call_reducer_variants("enter_app_lobby", &[])
    }

    #[func]
    fn enter_instance(&mut self, instance_id: i64) -> bool {
        if instance_id < 0 {
            self.core.emit_error("enter_instance", "instance_id must be non-negative.".to_string());
            return false;
        }
        self.call_reducer_variants("enter_instance", &[instance_id.to_variant()])
    }

    #[func]
    fn create_instance(&mut self, space_key: GString, parent_instance_id: i64) -> bool {
        if parent_instance_id < 0 {
            self.core.emit_error(
                "create_instance",
                "parent_instance_id must be non-negative; use 0 for no parent.".to_string(),
            );
            return false;
        }
        self.call_reducer_variants(
            "create_instance",
            &[space_key.to_variant(), parent_instance_id.to_variant()],
        )
    }

    // -- Signals -----------------------------------------------------------

    #[signal]
    fn db_event(topic: GString, payload: Dictionary<Variant, Variant>);

    #[signal]
    fn reducer_result(reducer: GString, success: bool, error: GString);

    #[signal]
    fn subscription_applied(slot: GString);

    #[signal]
    fn subscription_ended(slot: GString);

    #[signal]
    fn subscription_error(slot: GString, error: GString);

    #[signal]
    fn table_row_event(table: GString, event: GString, payload: Dictionary<Variant, Variant>);

    #[signal]
    fn table_row_change(
        table: GString,
        event: GString,
        old_payload: Dictionary<Variant, Variant>,
        new_payload: Dictionary<Variant, Variant>,
    );

    #[signal]
    fn connected(identity_hex: GString);

    #[signal]
    fn connection_error(message: GString);

    #[signal]
    fn disconnected(reason: GString);
