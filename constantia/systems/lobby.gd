extends Control

@onready var welcome_label: Label = %WelcomeLabel
@onready var logout_btn: Button = %LogoutBtn
@onready var enter_hub_btn: Button = %EnterHubBtn
@onready var admin_btn: Button = %AdminBtn
@onready var status_label: Label = %StatusLabel

func _ready() -> void:
	logout_btn.pressed.connect(_on_logout_pressed)
	enter_hub_btn.pressed.connect(_on_enter_hub_pressed)
	admin_btn.pressed.connect(_on_admin_pressed)
	PlayerSession.session_updated.connect(_on_session_updated)
	PlayerSession.session_ready.connect(_on_session_updated)
	PlayerSession.refresh_from_db()
	_update_welcome_label()
	_update_admin_button()
	status_label.text = ""

func _exit_tree() -> void:
	if PlayerSession.session_updated.is_connected(_on_session_updated):
		PlayerSession.session_updated.disconnect(_on_session_updated)
	if PlayerSession.session_ready.is_connected(_on_session_updated):
		PlayerSession.session_ready.disconnect(_on_session_updated)

func _on_session_updated() -> void:
	_update_welcome_label()
	_update_admin_button()

func _on_logout_pressed():
	Auth.logout()
	Global.game_controller.change_scene("login_screen")

func _on_enter_hub_pressed() -> void:
	enter_hub_btn.disabled = true
	status_label.text = "Entering Test Place..."
	Global.game_controller.change_scene("test_place")

func _on_admin_pressed() -> void:
	Global.game_controller.toggle_admin_panel()

func _on_enter_hub_failed(error: String) -> void:
	enter_hub_btn.disabled = false
	if "no such reducer" in error.to_lower():
		status_label.text = "Server schema is out of date. Republish constantia-db and try again."
	else:
		status_label.text = "Could not enter Test Place: %s" % error

func _update_welcome_label() -> void:
	var _name := PlayerSession.username.strip_edges()
	welcome_label.text = "Welcome, %s" % (_name if not _name.is_empty() else "player")

func _update_admin_button() -> void:
	admin_btn.visible = PlayerSession.is_admin
