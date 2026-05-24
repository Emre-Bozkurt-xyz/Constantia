extends Node
class_name AuthFlowBase

const TOKEN_STORAGE_PATH := "user://auth_token.cfg"

signal auth_started
signal auth_error(reason: String)
signal auth_cancelled
signal auth_success(token_data: Dictionary)

func configure(_auth0_domain: String, _auth0_client_id: String, _scopes: PackedStringArray, _redirect_uri: String, _stdb_uri: String, _stdb_database: String) -> void:
	pass

func begin_login() -> void:
	push_error("%s must implement begin_login()." % get_class())

func begin_browser_logout() -> void:
	pass

func clear_cached_token() -> void:
	var absolute_path := ProjectSettings.globalize_path(TOKEN_STORAGE_PATH)
	if FileAccess.file_exists(absolute_path):
		DirAccess.remove_absolute(absolute_path)

func _load_token() -> Dictionary:
	if not ResourceLoader.exists(TOKEN_STORAGE_PATH):
		return {}

	var config := ConfigFile.new()
	var err := config.load(TOKEN_STORAGE_PATH)
	if err != OK:
		return {}

	if config.has_section("token"):
		return {
			"access_token": config.get_value("token", "access_token", ""),
			"id_token": config.get_value("token", "id_token", ""),
			"token_type": config.get_value("token", "token_type", "Bearer"),
			"expires_in": config.get_value("token", "expires_in", 0),
		}

	return {}

func _save_token(token_data: Dictionary) -> void:
	var config := ConfigFile.new()
	config.set_value("token", "access_token", token_data.get("access_token", ""))
	config.set_value("token", "id_token", token_data.get("id_token", ""))
	config.set_value("token", "token_type", token_data.get("token_type", "Bearer"))
	config.set_value("token", "expires_in", token_data.get("expires_in", 0))
	config.save(TOKEN_STORAGE_PATH)

func auto_login_if_available() -> bool:
	if DB.has_saved_credentials():
		return true

	var token := _load_token()
	if token.is_empty() or token.get("access_token", "").is_empty():
		return false

	auth_started.emit()
	auth_success.emit(token)
	return true
