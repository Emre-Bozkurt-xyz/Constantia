extends Node

# Canonical gameplay-facing session source of truth.
# Other scripts should read local player identity/profile/runtime from this
# singleton instead of querying Auth/DB independently.

signal session_ready
signal session_updated
signal session_cleared

const PROFILE_SYNC_ATTEMPTS := 20
const PROFILE_SYNC_DELAY_SEC := 0.1

var authenticated: bool = false
var profile_ready: bool = false

var identity_hex: String = ""
var player_id: int = -1
var username: String = ""
var runtime: Dictionary = {}
var token_data: Dictionary = {}
var login_source: String = "none" # "oauth" | "resume" | "none"

func _ready() -> void:
	Auth.auth_login_succeeded.connect(_on_auth_login_succeeded)
	DB.connected.connect(_on_db_connected)
	DB.disconnected.connect(_on_db_disconnected)
	DB.table_row_event.connect(_on_table_row_event)

	if DB.is_connected():
		authenticated = true
		refresh_from_db()

func _exit_tree() -> void:
	if Auth.auth_login_succeeded.is_connected(_on_auth_login_succeeded):
		Auth.auth_login_succeeded.disconnect(_on_auth_login_succeeded)
	if DB.connected.is_connected(_on_db_connected):
		DB.connected.disconnect(_on_db_connected)
	if DB.disconnected.is_connected(_on_db_disconnected):
		DB.disconnected.disconnect(_on_db_disconnected)
	if DB.table_row_event.is_connected(_on_table_row_event):
		DB.table_row_event.disconnect(_on_table_row_event)

func refresh_from_db() -> void:
	identity_hex = String(DB.local_identity_hex())
	var profile = DB.tables.player_profile.find("identity", identity_hex)
	profile_ready = not profile.is_empty()

	if profile_ready:
		player_id = int(profile.get("player_id", -1))
		username = String(profile.get("username", ""))
		runtime = DB.tables.player_runtime.find("player_id", player_id)
		session_updated.emit()
		session_ready.emit()
	else:
		player_id = -1
		username = ""
		runtime = {}
		session_updated.emit()

func get_query_baseline() -> Dictionary:
	return {
		"authenticated": authenticated,
		"profile_ready": profile_ready,
		"identity_hex": identity_hex,
		"player_id": player_id,
		"username": username,
		"login_source": login_source,
	}

func _on_auth_login_succeeded(identity: String, token: Dictionary) -> void:
	authenticated = true
	identity_hex = identity
	token_data = token.duplicate(true)
	login_source = "oauth" if not token_data.is_empty() else "resume"

func _on_db_connected(_identity_hex: String) -> void:
	authenticated = true
	for _i in range(PROFILE_SYNC_ATTEMPTS):
		refresh_from_db()
		if profile_ready:
			return
		await get_tree().create_timer(PROFILE_SYNC_DELAY_SEC).timeout

func _on_db_disconnected(_reason: String) -> void:
	authenticated = false
	profile_ready = false
	identity_hex = ""
	player_id = -1
	username = ""
	runtime = {}
	token_data = {}
	login_source = "none"
	session_cleared.emit()

func _on_table_row_event(table: String, _event_name: String, payload: Dictionary) -> void:
	if not authenticated:
		return

	if table == "player_profile":
		var payload_identity := String(payload.get("identity", ""))
		if payload_identity == identity_hex:
			player_id = int(payload.get("player_id", -1))
			username = String(payload.get("username", ""))
			profile_ready = true
			session_updated.emit()
			session_ready.emit()
			return

	if table == "player_runtime":
		var payload_player_id := int(payload.get("player_id", -1))
		if payload_player_id == player_id and player_id >= 0:
			runtime = payload.duplicate(true)
			session_updated.emit()
