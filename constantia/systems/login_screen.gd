extends Control

@onready var username: LineEdit = %Username
@onready var submit_btn: Button = %SubmitBtn
@onready var use_different_account_btn: Button = %UseDifferentAccountBtn
@onready var username_label: Label = %UsernameLabel
@onready var status_label: Label = %StatusLabel

var _pending_username: String = ""
const NEXT_SCENE_NAME := "lobby"

enum LoginStep {
	AUTH,
	USERNAME_SETUP,
}

var _step: LoginStep = LoginStep.AUTH
const PROFILE_SYNC_ATTEMPTS := 20
const PROFILE_SYNC_DELAY_SEC := 0.1
const DELAY_TO_CONTINUE_ON_RESUME := 1.0
const DELAY_TO_WELCOME_MSG_ON_RESUME := 0.5

func _ready() -> void:
	status_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_apply_step(LoginStep.AUTH)
	submit_btn.pressed.connect(_on_submit_pressed)
	use_different_account_btn.pressed.connect(_on_use_different_account_pressed)
	Auth.auth_login_started.connect(_on_auth_login_started)
	Auth.auth_login_failed.connect(_on_auth_login_failed)
	Auth.auth_login_succeeded.connect(_on_auth_login_succeeded)
	DB.reducer_result.connect(_on_db_reducer_result)
	
	# Auto-login if saved session exists (deferred to allow Auth to initialize)
	call_deferred(&"_check_auto_login")

func _exit_tree() -> void:
	if Auth.auth_login_started.is_connected(_on_auth_login_started):
		Auth.auth_login_started.disconnect(_on_auth_login_started)
	if Auth.auth_login_failed.is_connected(_on_auth_login_failed):
		Auth.auth_login_failed.disconnect(_on_auth_login_failed)
	if Auth.auth_login_succeeded.is_connected(_on_auth_login_succeeded):
		Auth.auth_login_succeeded.disconnect(_on_auth_login_succeeded)
	if DB.reducer_result.is_connected(_on_db_reducer_result):
		DB.reducer_result.disconnect(_on_db_reducer_result)

func _on_submit_pressed():
	if _step == LoginStep.AUTH:
		submit_btn.disabled = true
		submit_btn.text = "Connecting..."
		_set_status("Checking saved session...")
		Auth.begin_login()
		return

	_pending_username = username.text.strip_edges()
	if _pending_username.is_empty():
		_set_status("Please enter a username.", true)
		return

	submit_btn.disabled = true
	if not DB.reducers.register_or_login(_pending_username):
		_on_auth_login_failed("Failed to submit register_or_login reducer.")
		return
	submit_btn.text = "Creating profile..."
	_set_status("Creating profile...")

func _on_auth_login_started() -> void:
	submit_btn.text = "Opening browser..."
	_set_status("Browser opened. Complete sign-in and return to the game.")

func _on_auth_login_failed(reason: String) -> void:
	submit_btn.disabled = false
	use_different_account_btn.visible = false
	if _step == LoginStep.AUTH:
		submit_btn.text = "Login"
	else:
		submit_btn.text = "Create Profile"
	_set_status(_format_login_failure(reason), true)
	push_warning("Login failed: %s" % reason)

func _format_login_failure(reason: String) -> String:
	var r := reason.to_lower()
	if _is_already_online_error(reason):
		return "That account is already online in another client. Close that session and try again, or use a different account."
	if "trouble reaching the game server" in r:
		return "Login failed: Trouble reaching the game server."
	if "failed to connect" in r or "connection refused" in r or "timed out" in r or "timeout" in r:
		return "Login failed: Trouble reaching the game server."
	return "Login failed: %s" % reason

func _on_auth_login_succeeded(identity_hex: String, token_data: Dictionary) -> void:
	await _resolve_profile_or_setup(identity_hex, token_data)

func _on_db_reducer_result(reducer: String, success: bool, error: String) -> void:
	if reducer != "register_or_login":
		return

	if not success:
		if _is_already_online_error(error):
			_on_account_already_online(error)
			return
		_on_auth_login_failed(error)
		return

	_go_to_next_scene()

func _on_account_already_online(error: String) -> void:
	DB.disconnect()
	submit_btn.disabled = false
	submit_btn.text = "Try Again"
	use_different_account_btn.visible = true
	_set_status(_format_login_failure(error), true)

func _on_use_different_account_pressed() -> void:
	use_different_account_btn.visible = false
	submit_btn.disabled = false
	submit_btn.text = "Login"
	_pending_username = ""
	DB.disconnect()
	Auth.clear_local_login_credentials()
	_set_status("Local login was cleared. Press Login to choose another account.")

func _resolve_username(token_data: Dictionary) -> String:
	if not _pending_username.is_empty():
		return _pending_username

	var claim_order := ["preferred_username", "nickname", "name", "email", "sub"]
	for key in claim_order:
		var value: String = token_data.get(key, "").strip_edges()
		if not value.is_empty():
			if key == "email":
				return value.split("@")[0]
			return value

	return "player"

func _resolve_profile_or_setup(identity_hex: String, token_data: Dictionary) -> void:
	_set_status("Logging you in...")
	for _i in range(PROFILE_SYNC_ATTEMPTS):
		var profile = DB.tables.player_profile.find("identity", identity_hex)
		var exists = not profile.is_empty()
		var profile_identity: String = profile.get("identity", "")
		if exists and (identity_hex.is_empty() or profile_identity == identity_hex):
			var existing_username := String(profile.get("username", "")).strip_edges()
			if existing_username.is_empty():
				break

			_pending_username = existing_username
			_set_status("Welcome back %s. Claiming session..." % existing_username)
			if not DB.reducers.register_or_login(existing_username):
				_on_auth_login_failed("Failed to submit register_or_login reducer.")
			return

		await get_tree().create_timer(PROFILE_SYNC_DELAY_SEC).timeout

	username.text = _resolve_username(token_data)
	_apply_step(LoginStep.USERNAME_SETUP)
	_set_status("First-time sign-in. Pick a username to create your profile.")

func _go_to_next_scene() -> void:
	submit_btn.disabled = false
	var controller := get_parent()
	if controller != null and controller.has_method("change_scene"):
		var target_path := "res://scenes/%s.tscn" % NEXT_SCENE_NAME
		if ResourceLoader.exists(target_path):
			controller.call("change_scene", NEXT_SCENE_NAME)
		else:
			var msg := "Login succeeded, but next scene is missing: %s" % target_path
			_set_status(msg, true)
			push_warning(msg)

func _apply_step(step: LoginStep) -> void:
	_step = step
	use_different_account_btn.visible = false
	if step == LoginStep.AUTH:
		username.visible = false
		username_label.visible = false
		submit_btn.text = "Login"
		submit_btn.disabled = false
	else:
		username.visible = true
		username_label.visible = true
		submit_btn.text = "Create Profile"
		submit_btn.disabled = false
		username.grab_focus()

func _is_already_online_error(reason: String) -> bool:
	return "already online" in reason.to_lower()

func _set_status(message: String, is_error: bool = false) -> void:
	if status_label == null:
		return
	status_label.text = message
	status_label.modulate = Color(1.0, 0.45, 0.45) if is_error else Color(0.85, 0.95, 1.0)

func _check_auto_login() -> void:
	if Auth.auto_login_if_available():
		_set_status("Resuming saved session...")
		submit_btn.text = "Logging in..."
		submit_btn.disabled = true
		Auth.begin_login()
