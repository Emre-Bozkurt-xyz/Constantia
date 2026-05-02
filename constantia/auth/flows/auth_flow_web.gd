extends AuthFlowBase
class_name WebAuthFlow

const OAUTH2_PKCE_SCRIPT := preload("res://addons/OAuth2Plugin/util/OAuth2PKCE.gd")

var _auth0_domain: String = ""
var _auth0_client_id: String = ""
var _scopes: PackedStringArray = []
var _redirect_uri: String = ""
var _state: String = ""
var _awaiting_message: bool = false

func _ready() -> void:
	set_process(false)
	if OS.has_feature("web"):
		_install_message_listener()

func configure(auth0_domain: String, auth0_client_id: String, scopes: PackedStringArray, redirect_uri: String, _stdb_uri: String, _stdb_database: String) -> void:
	_auth0_domain = auth0_domain
	_auth0_client_id = auth0_client_id
	_scopes = scopes
	_redirect_uri = redirect_uri

func begin_login() -> void:
	if not OS.has_feature("web"):
		auth_error.emit("Web auth flow requires a web build.")
		return

	if _auth0_domain.is_empty() or _auth0_client_id.is_empty():
		auth_error.emit("Missing Auth0 domain or client id.")
		return

	if _redirect_uri.is_empty():
		auth_error.emit("Missing web redirect uri.")
		return

	_install_message_listener()
	_state = OAuth2PKCE.generate_verifier().left(32)

	var origin := _get_window_origin()
	var callback_url := _build_callback_url(origin)

	auth_started.emit()
	_open_popup(callback_url)
	_awaiting_message = true
	set_process(true)

func _process(_delta: float) -> void:
	if not _awaiting_message:
		return

	var payload_text := _consume_auth_payload()
	if payload_text.is_empty():
		return

	var json := JSON.new()
	if json.parse(payload_text) != OK:
		auth_error.emit("Failed to parse auth callback payload.")
		_end_wait()
		return

	var data: Dictionary = json.get_data()
	if not data.has("type") or String(data["type"]) != "constantia-auth":
		return

	if data.has("state") and not _state.is_empty() and String(data["state"]) != _state:
		auth_error.emit("OAuth state mismatch.")
		_end_wait()
		return

	if data.has("error"):
		auth_error.emit(String(data["error"]))
		_end_wait()
		return

	if data.has("token_data") and data["token_data"] is Dictionary:
		auth_success.emit(data["token_data"])
		_end_wait()
		return

	_end_wait()
	auth_error.emit("Missing token data from auth callback.")

func _end_wait() -> void:
	_awaiting_message = false
	set_process(false)

func _get_window_origin() -> String:
	if not OS.has_feature("web"):
		return ""
	return String(JavaScriptBridge.eval("window.location.origin"))

func _open_popup(url: String) -> void:
	var safe_url := _js_escape(url)
	var js := "var url=\"%s\";var w=window.open(url,'constantia-auth','width=520,height=700');if(!w){window.location.href=url;}" % safe_url
	JavaScriptBridge.eval(js)

func _install_message_listener() -> void:
	var js := """
if (!window.__constantia_auth_listener) {
	window.__constantia_auth_payload = "";
	window.__constantia_auth_listener = function(event) {
		try {
			var data = event.data;
			if (!data || data.type !== "constantia-auth") return;
			window.__constantia_auth_payload = JSON.stringify(data);
		} catch (e) {}
	};
	window.addEventListener("message", window.__constantia_auth_listener);
}
"""
	JavaScriptBridge.eval(js)

func _consume_auth_payload() -> String:
	var payload_text: String = String(JavaScriptBridge.eval("window.__constantia_auth_payload || ''"))
	if payload_text.is_empty():
		return ""
	JavaScriptBridge.eval("window.__constantia_auth_payload = ''")
	return payload_text

func _build_callback_url(origin: String) -> String:
	var params := {
		"client_id": _auth0_client_id,
		"auth0_domain": _auth0_domain,
		"scope": " ".join(_scopes),
		"state": _state,
	}
	if not origin.is_empty():
		params["origin"] = origin
	return _append_query(_redirect_uri, params)

func _append_query(base_url: String, params: Dictionary) -> String:
	var parts: Array[String] = []
	for key in params:
		var value := String(params[key])
		if value.is_empty():
			continue
		parts.append("%s=%s" % [String(key).uri_encode(), value.uri_encode()])

	if parts.is_empty():
		return base_url

	var separator := "?" if base_url.find("?") == -1 else "&"
	return base_url + separator + "&".join(parts)

func _js_escape(value: String) -> String:
	return value.replace("\\", "\\\\").replace("\"", "\\\"")
