extends AuthFlowBase
class_name DesktopAuthFlow

const OAUTH2_PKCE_SCRIPT := preload("res://addons/OAuth2Plugin/util/OAuth2PKCE.gd")
const LOOPBACK_RESPONSE_HTML := """
<!doctype html>
<html lang="en">
<head>
	<meta charset="utf-8" />
	<meta name="viewport" content="width=device-width, initial-scale=1" />
	<title>Login Complete</title>
	<style>
		:root {
			--bg: #0b1020;
			--card: #121a30;
			--text: #eef3ff;
			--muted: #9db0d6;
			--accent: #22c55e;
			--ring: rgba(34, 197, 94, 0.35);
		}
		* { box-sizing: border-box; }
		html, body { height: 100%; }
		body {
			margin: 0;
			font-family: "Segoe UI", "Helvetica Neue", Arial, sans-serif;
			color: var(--text);
			background:
				radial-gradient(1200px 800px at 20% -10%, #1f2a4f 0%, transparent 60%),
				radial-gradient(900px 600px at 100% 100%, #173a31 0%, transparent 50%),
				var(--bg);
			display: grid;
			place-items: center;
			padding: 20px;
		}
		.card {
			width: min(560px, 100%);
			background: linear-gradient(180deg, rgba(255,255,255,0.03), rgba(255,255,255,0.01));
			border: 1px solid rgba(255,255,255,0.08);
			border-radius: 16px;
			box-shadow: 0 16px 40px rgba(0, 0, 0, 0.35);
			padding: 26px 24px;
			text-align: center;
		}
		.badge {
			width: 48px;
			height: 48px;
			border-radius: 50%;
			margin: 0 auto 14px;
			display: grid;
			place-items: center;
			background: rgba(34, 197, 94, 0.14);
			box-shadow: 0 0 0 6px var(--ring);
			color: var(--accent);
			font-size: 24px;
			font-weight: 700;
		}
		h1 {
			margin: 0 0 8px;
			font-size: clamp(24px, 3.2vw, 32px);
			line-height: 1.15;
			letter-spacing: 0.2px;
		}
		p {
			margin: 0;
			color: var(--muted);
			font-size: clamp(14px, 2.2vw, 16px);
			line-height: 1.55;
		}
	</style>
</head>
<body>
	<main class="card" role="main" aria-live="polite">
		<div class="badge" aria-hidden="true">✓</div>
		<h1>Login complete</h1>
		<p>You can close this tab and return to the game.</p>
	</main>
</body>
</html>
"""
const LOGOUT_COMPLETE_HTML := """
<!doctype html>
<html lang="en">
<head>
	<meta charset="utf-8" />
	<meta name="viewport" content="width=device-width, initial-scale=1" />
	<title>Logged Out</title>
	<style>
		html, body {
			height: 100%;
			margin: 0;
			font-family: "Segoe UI", "Helvetica Neue", Arial, sans-serif;
			background: #101418;
			color: #f3f7fb;
			display: grid;
			place-items: center;
		}
		main {
			max-width: 520px;
			padding: 28px;
			text-align: center;
		}
		h1 {
			margin: 0 0 10px;
			font-size: 30px;
		}
		p {
			margin: 0;
			color: #aab7c4;
			line-height: 1.5;
		}
	</style>
</head>
<body>
	<main>
		<h1>Logged out</h1>
		<p>You can close this tab and return to the game.</p>
	</main>
</body>
</html>
"""
@export var default_redirect_host: String = "127.0.0.1"
@export var default_redirect_port: int = 8765
@export var logout_redirect_uri: String = "http://127.0.0.1:8787/logout"
@export var force_account_picker: bool = true
@export var federated_logout: bool = false

var _auth0_domain: String = ""
var _auth0_client_id: String = ""
var _scopes: PackedStringArray = []
var _redirect_uri: String = ""
var _redirect_host: String = "127.0.0.1"
var _redirect_port: int = 8765
var _logout_host: String = "127.0.0.1"
var _logout_port: int = 8787

var _state: String = ""
var _code_verifier: String = ""
var _server: TCPServer
var _peer: StreamPeerTCP
var _request_buffer: String = ""
var _http_request: HTTPRequest
var _awaiting_token_exchange: bool = false
var _listener_mode: StringName = &"none"

func _ready() -> void:
	_redirect_host = default_redirect_host
	_redirect_port = default_redirect_port
	_http_request = HTTPRequest.new()
	add_child(_http_request)
	_http_request.request_completed.connect(_on_token_request_completed)
	set_process(false)

func configure(auth0_domain: String, auth0_client_id: String, scopes: PackedStringArray, redirect_uri: String, _stdb_uri: String, _stdb_database: String) -> void:
	_auth0_domain = auth0_domain
	_auth0_client_id = auth0_client_id
	_scopes = scopes
	_redirect_uri = redirect_uri
	var parsed := _parse_redirect_uri(redirect_uri)
	if parsed.host != "":
		_redirect_host = parsed.host
	if parsed.port > 0:
		_redirect_port = parsed.port
	_configure_logout_redirect()

func begin_login() -> void:
	if _auth0_domain.is_empty() or _auth0_client_id.is_empty():
		auth_error.emit("Missing Auth0 domain or client id.")
		return

	if _redirect_uri.is_empty():
		auth_error.emit("Missing desktop redirect uri.")
		return

	if not _start_listener(_redirect_host, _redirect_port, &"login"):
		return

	_state = OAuth2PKCE.generate_verifier().left(32)
	_code_verifier = OAuth2PKCE.generate_verifier()

	var params := {
		"client_id": _auth0_client_id,
		"redirect_uri": _redirect_uri,
		"response_type": "code",
		"state": _state,
		"scope": " ".join(_scopes),
		"code_challenge": OAuth2PKCE.generate_challenge(_code_verifier),
		"code_challenge_method": "S256",
	}
	if force_account_picker:
		params["prompt"] = "login select_account"

	auth_started.emit()
	OS.shell_open(_build_authorize_url(params))
	set_process(true)

func begin_browser_logout() -> void:
	if _auth0_domain.is_empty():
		return

	var params := {}
	if not _auth0_client_id.is_empty():
		params["client_id"] = _auth0_client_id
	var listening_for_logout := _start_listener(_logout_host, _logout_port, &"logout")
	if listening_for_logout:
		params["returnTo"] = logout_redirect_uri
	else:
		push_warning("Could not listen for Auth0 logout redirect at %s." % logout_redirect_uri)
	if federated_logout:
		params["federated"] = ""

	OS.shell_open(_build_auth0_url("v2/logout", params))
	if listening_for_logout:
		set_process(true)

func _process(_delta: float) -> void:
	if _server == null:
		return

	if _peer == null and _server.is_connection_available():
		_peer = _server.take_connection()
		_request_buffer = ""

	if _peer == null:
		return

	var available := _peer.get_available_bytes()
	if available <= 0:
		return

	_request_buffer += _peer.get_utf8_string(available)
	if _request_buffer.find("\r\n\r\n") == -1:
		return

	match _listener_mode:
		&"login":
			_handle_callback_request(_request_buffer)
		&"logout":
			_handle_logout_request()
		_:
			_shutdown_listener()

func _handle_callback_request(request_text: String) -> void:
	var request_line := request_text.split("\r\n", false)[0]
	var request_parts := request_line.split(" ")
	if request_parts.size() < 2:
		_auth_error_and_shutdown("Malformed callback request.")
		return

	var path := request_parts[1]
	var query := ""
	var question_mark := path.find("?")
	if question_mark >= 0:
		query = path.substr(question_mark + 1)

	var params := _parse_query_string(query)
	if params.is_empty():
		_auth_error_and_shutdown("Callback did not contain any query parameters.")
		return

	if params.has("error"):
		_auth_error_and_shutdown(String(params.get("error_description", "OAuth error")))
		return

	var incoming_state := String(params.get("state", ""))
	if _state.is_empty() or incoming_state != _state:
		_auth_error_and_shutdown("OAuth state mismatch.")
		return

	var code := String(params.get("code", ""))
	if code.is_empty():
		_auth_error_and_shutdown("Callback did not include an authorization code.")
		return

	_respond_ok()
	_shutdown_listener()
	_exchange_code(code)

func _exchange_code(code: String) -> void:
	_awaiting_token_exchange = true
	var body_params := {
		"client_id": _auth0_client_id,
		"grant_type": "authorization_code",
		"code": code,
		"redirect_uri": _redirect_uri,
		"code_verifier": _code_verifier,
	}

	var query_string := ""
	for key in body_params:
		query_string += "%s=%s&" % [String(key).uri_encode(), String(body_params[key]).uri_encode()]

	var headers := [
		"Content-Type: application/x-www-form-urlencoded",
		"Accept: application/json",
	]

	_http_request.request("https://%s/oauth/token" % _auth0_domain, headers, HTTPClient.METHOD_POST, query_string)

func _handle_logout_request() -> void:
	_respond_html(LOGOUT_COMPLETE_HTML)
	_shutdown_listener()

func _on_token_request_completed(result, response_code, _headers, body) -> void:
	_awaiting_token_exchange = false
	if result != HTTPRequest.RESULT_SUCCESS or response_code >= 400:
		auth_error.emit("Token exchange failed. Code: %d" % response_code)
		return

	var json := JSON.new()
	var parse_error := json.parse(body.get_string_from_utf8())
	if parse_error != OK:
		auth_error.emit("Failed to parse token response")
		return

	var data: Dictionary = json.get_data()
	if data.has("error"):
		auth_error.emit(String(data.get("error_description", "Token Error")))
		return

	_save_token(data)
	auth_success.emit(data)

func _start_listener(host: String, port: int, mode: StringName) -> bool:
	_shutdown_listener()
	_server = TCPServer.new()
	var err := _server.listen(port, host)
	if err != OK:
		_server = null
		if mode == &"login":
			auth_error.emit("Failed to bind localhost callback port %d." % port)
		return false

	_listener_mode = mode
	return true

func _shutdown_listener() -> void:
	if _peer != null:
		_peer.disconnect_from_host()
		_peer = null
	_server = null
	_listener_mode = &"none"
	set_process(false)

func _respond_ok() -> void:
	_respond_html(LOOPBACK_RESPONSE_HTML)

func _respond_html(body: String) -> void:
	if _peer == null:
		return

	var response := "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: %d\r\nConnection: close\r\n\r\n%s" % [body.to_utf8_buffer().size(), body]
	_peer.put_data(response.to_utf8_buffer())

func _auth_error_and_shutdown(message: String) -> void:
	_shutdown_listener()
	auth_error.emit(message)

func _build_authorize_url(params: Dictionary) -> String:
	return _build_auth0_url("authorize", params)

func _build_auth0_url(path: String, params: Dictionary) -> String:
	var query_parts: Array[String] = []
	for key in params:
		query_parts.append("%s=%s" % [String(key).uri_encode(), String(params[key]).uri_encode()])

	var normalized_path := path
	if normalized_path.begins_with("/"):
		normalized_path = normalized_path.substr(1)

	var base_url := "https://%s/%s" % [_auth0_domain, normalized_path]
	if query_parts.is_empty():
		return base_url

	return "%s?%s" % [base_url, "&".join(query_parts)]

func _parse_query_string(query: String) -> Dictionary:
	var result: Dictionary = {}
	for pair in query.split("&"):
		if pair.is_empty():
			continue
		var parts := pair.split("=", false, 2)
		if parts.size() == 2:
			result[parts[0].uri_decode()] = parts[1].uri_decode()
	return result

func _parse_redirect_uri(uri: String) -> Dictionary:
	var result := {"host": "", "port": -1}
	if uri.is_empty():
		return result

	var scheme_split := uri.split("://", false, 2)
	if scheme_split.size() != 2:
		return result

	var host_part := scheme_split[1]
	var slash_index := host_part.find("/")
	if slash_index >= 0:
		host_part = host_part.substr(0, slash_index)

	var colon_index := host_part.rfind(":")
	if colon_index >= 0:
		result.host = host_part.substr(0, colon_index)
		result.port = int(host_part.substr(colon_index + 1))
	else:
		result.host = host_part

	return result

func _configure_logout_redirect() -> void:
	var parsed := _parse_redirect_uri(logout_redirect_uri)
	if parsed.host != "":
		_logout_host = parsed.host
	if parsed.port > 0:
		_logout_port = parsed.port
