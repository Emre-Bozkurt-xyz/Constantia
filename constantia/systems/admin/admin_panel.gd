class_name AdminPanel
extends Control

@onready var title_label: Label = %TitleLabel
@onready var status_label: Label = %StatusLabel
@onready var back_btn: Button = %BackBtn
@onready var tabs: TabContainer = %Tabs

func _ready() -> void:
	back_btn.pressed.connect(_on_back_pressed)
	PlayerSession.session_updated.connect(_on_session_updated)
	_refresh_access_state()

func _exit_tree() -> void:
	if PlayerSession.session_updated.is_connected(_on_session_updated):
		PlayerSession.session_updated.disconnect(_on_session_updated)

func _on_session_updated() -> void:
	_refresh_access_state()

func open_panel() -> void:
	_refresh_access_state()
	if not PlayerSession.is_admin:
		return

	visible = true

func close_panel() -> void:
	visible = false

func toggle_panel() -> void:
	if visible:
		close_panel()
	else:
		open_panel()

func _refresh_access_state() -> void:
	title_label.text = "Admin Tools"
	if not PlayerSession.is_admin:
		status_label.text = "Admin access required."
		tabs.visible = false
		if visible:
			close_panel()
		return

	status_label.text = "Signed in as %s (%s)" % [PlayerSession.username, PlayerSession.admin_role]
	tabs.visible = true

func _on_back_pressed() -> void:
	close_panel()
