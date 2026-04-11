extends Node
class_name AuthFlowBase

signal auth_started
signal auth_error(reason: String)
signal auth_cancelled
signal auth_success(token_data: Dictionary)

func configure(_auth0_domain: String, _auth0_client_id: String, _scopes: PackedStringArray, _redirect_uri: String, _stdb_uri: String, _stdb_database: String) -> void:
	pass

func begin_login() -> void:
	push_error("%s must implement begin_login()." % get_class())