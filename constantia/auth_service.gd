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
const DEFAULT_DESKTOP_LOGOUT_REDIRECT_URI := "http://127.0.0.1:8787/logout"
const DEFAULT_MAINCLOUD_HOST := "https://maincloud.spacetimedb.com"
const SETTING_PREFER_MAINCLOUD := "constantia/network/prefer_maincloud"
const SETTING_STDB_URI := "constantia/network/stdb_uri"
const SETTING_STDB_DATABASE := "constantia/network/stdb_database"
const SETTING_AUTH0_DOMAIN := "constantia/auth/auth0_domain"
const SETTING_AUTH0_CLIENT_ID := "constantia/auth/auth0_client_id"
const SETTING_FORCE_ACCOUNT_PICKER := "constantia/auth/force_account_picker"
const SETTING_LOGOUT_BROWSER_SESSION := "constantia/auth/logout_browser_session_on_logout"
const SETTING_DESKTOP_LOGOUT_REDIRECT_URI := "constantia/auth/desktop_logout_redirect_uri"
const SETTING_FEDERATED_LOGOUT := "constantia/auth/federated_logout"

# Android emulator uses 10.0.2.2 for host machine localhost.
@export var stdb_uri: String = ""
@export var stdb_database: String = ""
@export var auth0_domain: String = AUTH0_DOMAIN
@export var auth0_client_id: String = AUTH0_CLIENT_ID
@export var desktop_redirect_host: String = DEFAULT_DESKTOP_REDIRECT_HOST
@export var desktop_redirect_port: int = DEFAULT_DESKTOP_REDIRECT_PORT
@export var desktop_logout_redirect_uri: String = DEFAULT_DESKTOP_LOGOUT_REDIRECT_URI
@export var prefer_maincloud: bool = true
@export var force_account_picker: bool = true
@export var logout_browser_session_on_logout: bool = true
@export var federated_logout: bool = false

var _flow: AuthFlowBase
var _last_token_data: Dictionary = {}
var _awaiting_db_connect: bool = false
var _last_login_mode: String = "none"
var _oauth_id_token: String = ""
var _oauth_access_token: String = ""
var _oauth_token_kind_in_use: String = ""
var _oauth_fallback_attempted: bool = false

enum LoginMode {
	NONE,
	RESUME,
	OAUTH,
}

var _login_mode: LoginMode = LoginMode.NONE

func _ready() -> void:
	_apply_project_settings_overrides()
	ensure_flow()
	DB.connected.connect(_on_stdb_connected)
	DB.connection_error.connect(_on_stdb_connection_error)
	DB.disconnected.connect(_on_stdb_disconnected)

func _apply_project_settings_overrides() -> void:
	prefer_maincloud = bool(ProjectSettings.get_setting(SETTING_PREFER_MAINCLOUD, prefer_maincloud))
	stdb_uri = String(ProjectSettings.get_setting(SETTING_STDB_URI, stdb_uri)).strip_edges()
	stdb_database = String(ProjectSettings.get_setting(SETTING_STDB_DATABASE, stdb_database)).strip_edges()
	auth0_domain = String(ProjectSettings.get_setting(SETTING_AUTH0_DOMAIN, auth0_domain)).strip_edges()
	auth0_client_id = String(ProjectSettings.get_setting(SETTING_AUTH0_CLIENT_ID, auth0_client_id)).strip_edges()
	force_account_picker = bool(ProjectSettings.get_setting(SETTING_FORCE_ACCOUNT_PICKER, force_account_picker))
	logout_browser_session_on_logout = bool(ProjectSettings.get_setting(SETTING_LOGOUT_BROWSER_SESSION, logout_browser_session_on_logout))
	desktop_logout_redirect_uri = String(ProjectSettings.get_setting(SETTING_DESKTOP_LOGOUT_REDIRECT_URI, desktop_logout_redirect_uri)).strip_edges()
	federated_logout = bool(ProjectSettings.get_setting(SETTING_FEDERATED_LOGOUT, federated_logout))

func begin_login() -> void:
	ensure_flow()

	if DB.is_connected():
		var identity_hex := String(DB.local_identity_hex())
		if _last_login_mode == "none":
			_last_login_mode = "resume" if _last_token_data.is_empty() else "oauth"
		auth_login_succeeded.emit(identity_hex, _last_token_data)
		return

	var target := _resolved_db_target()
	var host: String = String(target["host"])
	var database: String = String(target["db"])

	if DB.has_saved_credentials():
		_login_mode = LoginMode.RESUME
		_last_token_data = {}
		_awaiting_db_connect = true
		if DB.connect_with_saved_credentials(host, database):
			return

		_awaiting_db_connect = false
		# Saved credentials can be stale/invalid after idle periods.
		# Force a clean OAuth login instead of leaving the user stuck.
		DB.clear_saved_credentials()
		_start_oauth_login()
		return

	_start_oauth_login()

func auto_login_if_available() -> bool:
	ensure_flow()
	return _flow.auto_login_if_available()

func _start_oauth_login() -> void:
	_login_mode = LoginMode.OAUTH
	_last_login_mode = "oauth"
	_flow.begin_login()

func ensure_flow() -> void:
	if _flow != null:
		return

	var flow: AuthFlowBase
	if OS.has_feature("android") or OS.has_feature("ios"):
		flow = AndroidAuthFlow.new()
		var target := _resolved_db_target()
		flow.configure(
			auth0_domain,
			auth0_client_id,
			AUTH_SCOPES,
			ANDROID_REDIRECT_URI,
			target.host,
			target.db,
		)
	else:
		flow = DesktopAuthFlow.new()
		flow.force_account_picker = force_account_picker
		flow.logout_redirect_uri = desktop_logout_redirect_uri
		flow.federated_logout = federated_logout
		var target := _resolved_db_target()
		flow.configure(
			auth0_domain,
			auth0_client_id,
			AUTH_SCOPES,
			"http://%s:%d/callback" % [desktop_redirect_host, desktop_redirect_port],
			target.host,
			target.db,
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
	_oauth_id_token = String(token_data.get("id_token", "")).strip_edges()
	_oauth_access_token = String(token_data.get("access_token", "")).strip_edges()
	_oauth_fallback_attempted = false

	var token_to_use := _oauth_id_token
	_oauth_token_kind_in_use = "id_token"
	if token_to_use.is_empty():
		token_to_use = _oauth_access_token
		_oauth_token_kind_in_use = "access_token"

	if token_to_use.is_empty():
		auth_login_failed.emit("Auth0 token response missing both id_token and access_token.")
		return

	var target := _resolved_db_target()
	var host: String = String(target["host"])
	var database: String = String(target["db"])

	_awaiting_db_connect = true
	_login_mode = LoginMode.OAUTH
	_last_login_mode = "oauth"
	if not DB.connect_with_token(host, database, token_to_use):
		_awaiting_db_connect = false
		auth_login_failed.emit(
			"DB refused connect_with_token request (host=%s db=%s token_len=%d)."
			% [host, database, token_to_use.length()]
		)

func _on_stdb_connected(identity_hex: String) -> void:
	if _login_mode == LoginMode.RESUME:
		_last_token_data = {}
		_last_login_mode = "resume"
	elif _login_mode == LoginMode.OAUTH:
		_last_login_mode = "oauth"

	_awaiting_db_connect = false
	_login_mode = LoginMode.NONE
	auth_login_succeeded.emit(identity_hex, _last_token_data)

func _on_stdb_connection_error(reason: String) -> void:
	if _login_mode == LoginMode.RESUME:
		_awaiting_db_connect = false
		if _is_resume_token_error(reason):
			DB.clear_saved_credentials()
			_start_oauth_login()
			return

		_login_mode = LoginMode.NONE
		auth_login_failed.emit(_friendly_server_unavailable_message())
		return

	if _login_mode == LoginMode.OAUTH and _is_resume_token_error(reason):
		if _try_oauth_fallback_token_connect():
			return

	_awaiting_db_connect = false
	_login_mode = LoginMode.NONE
	auth_login_failed.emit(_friendly_connect_failure_message(reason))

func _on_stdb_disconnected(reason: String) -> void:
	if _login_mode == LoginMode.RESUME and _awaiting_db_connect:
		_awaiting_db_connect = false
		if _is_resume_token_error(reason):
			DB.clear_saved_credentials()
			_start_oauth_login()
			return

		_login_mode = LoginMode.NONE
		auth_login_failed.emit(_friendly_server_unavailable_message())
		return

	if _awaiting_db_connect:
		if _login_mode == LoginMode.OAUTH and _is_resume_token_error(reason):
			if _try_oauth_fallback_token_connect():
				return

		_awaiting_db_connect = false
		_login_mode = LoginMode.NONE
		auth_login_failed.emit(_friendly_connect_failure_message(reason))

func logout() -> void:
	if DB.is_connected():
		DB.logout()
	DB.disconnect()
	clear_local_login_credentials()

func clear_local_login_credentials() -> void:
	DB.clear_saved_credentials()
	if _flow != null:
		_flow.clear_cached_token()
		if logout_browser_session_on_logout:
			_flow.begin_browser_logout()
	_last_token_data = {}
	_last_login_mode = "none"
	_login_mode = LoginMode.NONE
	_awaiting_db_connect = false
	_oauth_id_token = ""
	_oauth_access_token = ""
	_oauth_token_kind_in_use = ""
	_oauth_fallback_attempted = false

func is_authenticated() -> bool:
	return PlayerSession.authenticated

func get_token_data() -> Dictionary:
	return PlayerSession.token_data.duplicate(true)

func last_login_mode() -> String:
	return _last_login_mode

func _resolved_db_target() -> Dictionary:
	var host := stdb_uri.strip_edges()
	if host.is_empty():
		host = DEFAULT_MAINCLOUD_HOST if prefer_maincloud else String(DB.default_host())
	elif prefer_maincloud:
		var lower := host.to_lower()
		if "localhost" in lower or "127.0.0.1" in lower:
			host = DEFAULT_MAINCLOUD_HOST

	var database := stdb_database.strip_edges()
	if database.is_empty():
		database = String(DB.default_db_name())

	return {"host": host, "db": database}

func _is_resume_token_error(reason: String) -> bool:
	var r := reason.to_lower()
	if "expired" in r:
		return true
	if "unauthorized" in r:
		return true
	if "401" in r:
		return true
	if "token" in r and ("invalid" in r or "signature" in r):
		return true
	return false

func _friendly_server_unavailable_message() -> String:
	return "Trouble reaching the game server. Please try again in a moment."

func _friendly_connect_failure_message(reason: String) -> String:
	if _is_resume_token_error(reason):
		return "Login token was rejected by the server. Please try signing in again."
	if _looks_like_connectivity_issue(reason):
		return _friendly_server_unavailable_message()
	return "Login failed. Please try again."

func _try_oauth_fallback_token_connect() -> bool:
	if _oauth_fallback_attempted:
		return false

	var fallback_token := ""
	if _oauth_token_kind_in_use == "id_token":
		fallback_token = _oauth_access_token
		_oauth_token_kind_in_use = "access_token"
	else:
		fallback_token = _oauth_id_token
		_oauth_token_kind_in_use = "id_token"

	if fallback_token.is_empty():
		return false

	var target := _resolved_db_target()
	var host: String = String(target["host"])
	var database: String = String(target["db"])

	_oauth_fallback_attempted = true
	_awaiting_db_connect = true
	return DB.connect_with_token(host, database, fallback_token)

func _looks_like_connectivity_issue(reason: String) -> bool:
	var r := reason.to_lower()
	if "failed to connect" in r:
		return true
	if "connection refused" in r:
		return true
	if "timed out" in r or "timeout" in r:
		return true
	if "dns" in r or "host" in r or "network" in r:
		return true
	if "unreachable" in r:
		return true
	return false
