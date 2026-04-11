extends AuthFlowBase
class_name AndroidAuthFlow

var deeplink: Deeplink = Deeplink.new()
var oauth2: OAuth2 = OAuth2.new()

var _auth0_domain: String = ""
var _auth0_client_id: String = ""
var _scopes: PackedStringArray = []
var _redirect_uri: String = ""

func _ready() -> void:
	deeplink.scheme = "com.emsplace.constantia"
	deeplink.host = "auth"
	deeplink.path_prefix = "/callback"
	add_child(deeplink)

	oauth2.provider = OAuth2Config.Provider.AUTH0
	oauth2.provider_domain = _auth0_domain
	oauth2.android_client_id = _auth0_client_id
	oauth2.ios_client_id = _auth0_client_id
	oauth2.android_redirect_uri = _redirect_uri
	oauth2.ios_redirect_uri = _redirect_uri
	oauth2.provider_scopes = _scopes
	oauth2.provider_pkce_enabled = true
	oauth2.android_deeplink_path = NodePath("../Deeplink")
	oauth2.ios_deeplink_path = NodePath("../Deeplink")
	add_child(oauth2)
	deeplink.initialize()

	oauth2.auth_started.connect(func() -> void:
		auth_started.emit()
	)
	oauth2.auth_success.connect(func(token_data: Dictionary) -> void:
		auth_success.emit(token_data)
	)
	oauth2.auth_error.connect(func(reason: String) -> void:
		auth_error.emit(reason)
	)
	oauth2.auth_cancelled.connect(func() -> void:
		auth_cancelled.emit()
	)

func configure(auth0_domain: String, auth0_client_id: String, scopes: PackedStringArray, redirect_uri: String, _stdb_uri: String, _stdb_database: String) -> void:
	_auth0_domain = auth0_domain
	_auth0_client_id = auth0_client_id
	_scopes = scopes
	_redirect_uri = redirect_uri

func begin_login() -> void:
	if oauth2 == null:
		auth_error.emit("OAuth2 flow is not ready.")
		return
	oauth2.authorize()
