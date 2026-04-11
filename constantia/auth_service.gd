extends Node
class_name AuthService

signal auth_login_started
signal auth_login_failed(reason: String)
signal auth_login_succeeded(identity_hex: String, token_data: Dictionary)

const AUTH0_DOMAIN := "auth.ems-place.com"
const AUTH0_CLIENT_ID := "xURCnGXJWrcG49JALP836RSpm9m6imEy"
var AUTH_SCOPES := PackedStringArray(["openid", "profile", "email", "offline_access"])
const ANDROID_REDIRECT_URI := "com.emsplace.constantia://auth/callback"
const DEFAULT_DESKTOP_REDIRECT_HOST := "127.0.0.1"
const DEFAULT_DESKTOP_REDIRECT_PORT := 8765

# Android emulator uses 10.0.2.2 for host machine localhost.
@export var stdb_uri: String = "http://127.0.0.1:3000"
@export var stdb_database: String = "constantia-db"
@export var auth0_domain: String = AUTH0_DOMAIN
@export var auth0_client_id: String = AUTH0_CLIENT_ID
@export var desktop_redirect_host: String = DEFAULT_DESKTOP_REDIRECT_HOST
@export var desktop_redirect_port: int = DEFAULT_DESKTOP_REDIRECT_PORT

var _flow: AuthFlowBase
var _last_token_data: Dictionary = {}
var _awaiting_db_connect: bool = false

enum LoginMode {
	NONE,
	RESUME,
	OAUTH,
}

var _login_mode: LoginMode = LoginMode.NONE

func _ready() -> void:
	ensure_flow()
	DB.connected.connect(_on_stdb_connected)
	DB.connection_error.connect(_on_stdb_connection_error)
	DB.disconnected.connect(_on_stdb_disconnected)

func begin_login() -> void:
	ensure_flow()

	if DB.is_connected():
		var profile := DB.current_profile()
		var identity_hex := String(profile.get("identity", ""))
		auth_login_succeeded.emit(identity_hex, _last_token_data)
		return

	var host := stdb_uri.strip_edges()
	if host.is_empty():
		host = "http://127.0.0.1:3000"

	var database := stdb_database.strip_edges()
	if database.is_empty():
		database = "constantia-db"

	if DB.has_saved_credentials():
		_login_mode = LoginMode.RESUME
		_awaiting_db_connect = true
		if DB.connect_with_saved_credentials(host, database):
			return

	_start_oauth_login()

func _start_oauth_login() -> void:
	_login_mode = LoginMode.OAUTH
	_flow.begin_login()

func ensure_flow() -> void:
	if _flow != null:
		return

	var flow: AuthFlowBase
	if OS.has_feature("android") or OS.has_feature("ios"):
		flow = AndroidAuthFlow.new()
		flow.configure(
			auth0_domain,
			auth0_client_id,
			AUTH_SCOPES,
			ANDROID_REDIRECT_URI,
			stdb_uri,
			stdb_database,
		)
	else:
		flow = DesktopAuthFlow.new()
		flow.configure(
			auth0_domain,
			auth0_client_id,
			AUTH_SCOPES,
			"http://%s:%d/callback" % [desktop_redirect_host, desktop_redirect_port],
			stdb_uri,
			stdb_database,
		)

	add_child(flow)
	flow.auth_started.connect(func() -> void:
		auth_login_started.emit()
	)
	flow.auth_error.connect(func(reason: String) -> void:
		auth_login_failed.emit(reason)
	)
	flow.auth_cancelled.connect(func() -> void:
		auth_login_failed.emit("Login cancelled")
	)
	flow.auth_success.connect(_on_auth_success)
	_flow = flow

func _on_auth_success(token_data: Dictionary) -> void:
	_last_token_data = token_data

	var id_token := String(token_data.get("id_token", "")).strip_edges()
	if id_token.is_empty():
		auth_login_failed.emit("Auth0 token response missing id_token.")
		return

	var host := stdb_uri.strip_edges()
	if host.is_empty():
		host = "http://127.0.0.1:3000"

	var database := stdb_database.strip_edges()
	if database.is_empty():
		database = "constantia-db"

	_awaiting_db_connect = true
	_login_mode = LoginMode.OAUTH
	if not DB.connect_with_token(host, database, id_token):
		_awaiting_db_connect = false
		auth_login_failed.emit(
			"DB refused connect_with_token request (host=%s db=%s token_len=%d)."
			% [host, database, id_token.length()]
		)

func _on_stdb_connected(identity_hex: String) -> void:
	_awaiting_db_connect = false
	_login_mode = LoginMode.NONE
	auth_login_succeeded.emit(identity_hex, _last_token_data)

func _on_stdb_connection_error(reason: String) -> void:
	if _login_mode == LoginMode.RESUME:
		_awaiting_db_connect = false
		_start_oauth_login()
		return

	_awaiting_db_connect = false
	_login_mode = LoginMode.NONE
	auth_login_failed.emit("Spacetime connect failed: %s" % reason)

func _on_stdb_disconnected(reason: String) -> void:
	if _login_mode == LoginMode.RESUME and _awaiting_db_connect:
		_awaiting_db_connect = false
		_start_oauth_login()
		return

	if _awaiting_db_connect:
		_awaiting_db_connect = false
		_login_mode = LoginMode.NONE
		auth_login_failed.emit("Disconnected during login: %s" % reason)

func logout() -> void:
	if DB.is_connected():
		DB.logout()
	DB.disconnect()
	DB.clear_saved_credentials()
	_last_token_data = {}
	_login_mode = LoginMode.NONE
	_awaiting_db_connect = false

func is_authenticated() -> bool:
	return not _last_token_data.is_empty()

func get_token_data() -> Dictionary:
	return _last_token_data.duplicate(true)
