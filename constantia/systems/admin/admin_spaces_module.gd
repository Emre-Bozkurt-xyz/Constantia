class_name AdminSpacesModule
extends VBoxContainer

const SPACE_KINDS := ["App", "SocialHub", "Dungeon", "DungeonFloor", "Minigame"]

@onready var spaces_list: ItemList = %SpacesList
@onready var key_edit: LineEdit = %SpaceKeyEdit
@onready var kind_option: OptionButton = %SpaceKindOption
@onready var display_name_edit: LineEdit = %SpaceDisplayNameEdit
@onready var scene_path_edit: LineEdit = %SpaceScenePathEdit
@onready var save_btn: Button = %SaveSpaceBtn
@onready var new_btn: Button = %NewSpaceBtn
@onready var delete_btn: Button = %DeleteSpaceBtn
@onready var status_label: Label = %SpaceStatusLabel

func _ready() -> void:
	for kind in SPACE_KINDS:
		kind_option.add_item(kind)

	spaces_list.item_selected.connect(_on_space_selected)
	save_btn.pressed.connect(_on_save_pressed)
	new_btn.pressed.connect(_clear_form)
	delete_btn.pressed.connect(_on_delete_pressed)
	DB.tables.space_definition.changed.connect(_on_spaces_changed)
	DB.reducer_result.connect(_on_reducer_result)
	PlayerSession.session_updated.connect(_on_session_updated)
	_refresh_spaces()
	_apply_permissions()

func _exit_tree() -> void:
	if DB.tables.space_definition.changed.is_connected(_on_spaces_changed):
		DB.tables.space_definition.changed.disconnect(_on_spaces_changed)
	if DB.reducer_result.is_connected(_on_reducer_result):
		DB.reducer_result.disconnect(_on_reducer_result)
	if PlayerSession.session_updated.is_connected(_on_session_updated):
		PlayerSession.session_updated.disconnect(_on_session_updated)

func _refresh_spaces() -> void:
	var previous_key := key_edit.text.strip_edges()
	spaces_list.clear()

	var rows := DB.tables.space_definition.rows()
	rows.sort_custom(func(a: Dictionary, b: Dictionary) -> bool:
		return String(a.get("key", "")) < String(b.get("key", ""))
	)

	for row in rows:
		var key := String(row.get("key", ""))
		var label := "%s  [%s]" % [String(row.get("display_name", key)), key]
		var index := spaces_list.add_item(label)
		spaces_list.set_item_metadata(index, row.duplicate(true))
		if key == previous_key:
			spaces_list.select(index)

func _on_space_selected(index: int) -> void:
	var row: Dictionary = spaces_list.get_item_metadata(index)
	key_edit.text = String(row.get("key", ""))
	display_name_edit.text = String(row.get("display_name", ""))
	scene_path_edit.text = String(row.get("scene_path", ""))
	_select_kind(String(row.get("kind", "SocialHub")))
	status_label.text = ""

func _on_save_pressed() -> void:
	var key := key_edit.text.strip_edges()
	var display_name := display_name_edit.text.strip_edges()
	var scene_path := scene_path_edit.text.strip_edges()
	var kind := kind_option.get_item_text(kind_option.selected)

	if key.is_empty() or display_name.is_empty() or scene_path.is_empty():
		_set_status("Key, display name, and scene path are required.", true)
		return

	if not DB.reducers.upsert_space_definition(key, kind, display_name, scene_path):
		_set_status("Failed to submit space save reducer.", true)
		return

	_set_status("Saving space...")

func _on_delete_pressed() -> void:
	var key := key_edit.text.strip_edges()
	if key.is_empty():
		_set_status("Select a space before deleting.", true)
		return

	if not DB.reducers.delete_space_definition(key):
		_set_status("Failed to submit space delete reducer.", true)
		return

	_set_status("Deleting space...")

func _on_spaces_changed(_event_name: String, _old_row: Dictionary, _new_row: Dictionary) -> void:
	_refresh_spaces()

func _on_session_updated() -> void:
	_apply_permissions()

func _on_reducer_result(reducer_name: String, success: bool, error: String) -> void:
	if reducer_name != "upsert_space_definition" and reducer_name != "delete_space_definition":
		return

	if success:
		_set_status("Space operation completed.")
		if reducer_name == "delete_space_definition":
			_clear_form()
	else:
		_set_status(error, true)

func _clear_form() -> void:
	spaces_list.deselect_all()
	key_edit.text = ""
	display_name_edit.text = ""
	scene_path_edit.text = ""
	_select_kind("SocialHub")
	status_label.text = ""

func _select_kind(kind: String) -> void:
	for i in range(kind_option.item_count):
		if kind_option.get_item_text(i).to_lower() == kind.to_lower():
			kind_option.select(i)
			return
	kind_option.select(0)

func _apply_permissions() -> void:
	var role := PlayerSession.admin_role.to_lower()
	var can_save := role == "owner" or role == "developer"
	var can_delete := role == "owner"
	save_btn.disabled = not can_save
	new_btn.disabled = not can_save
	delete_btn.disabled = not can_delete

func _set_status(message: String, is_error: bool = false) -> void:
	status_label.text = message
	status_label.modulate = Color(1.0, 0.45, 0.45) if is_error else Color(0.72, 0.95, 0.78)
