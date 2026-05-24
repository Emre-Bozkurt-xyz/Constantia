class_name AdminUsersModule
extends VBoxContainer

const ADMIN_ROLES := ["Owner", "Developer", "Moderator"]

@onready var users_list: ItemList = %UsersList
@onready var user_details_label: Label = %UserDetailsLabel
@onready var role_option: OptionButton = %RoleOption
@onready var grant_btn: Button = %GrantRoleBtn
@onready var revoke_btn: Button = %RevokeRoleBtn
@onready var status_label: Label = %UserStatusLabel

var _selected_user: Dictionary = {}

func _ready() -> void:
	for role in ADMIN_ROLES:
		role_option.add_item(role)

	users_list.item_selected.connect(_on_user_selected)
	grant_btn.pressed.connect(_on_grant_pressed)
	revoke_btn.pressed.connect(_on_revoke_pressed)
	DB.tables.player_profile.changed.connect(_on_users_changed)
	DB.tables.player_presence.changed.connect(_on_users_changed)
	DB.tables.admin_grant.changed.connect(_on_users_changed)
	DB.reducer_result.connect(_on_reducer_result)
	PlayerSession.session_updated.connect(_on_session_updated)
	_refresh_users()

func _exit_tree() -> void:
	if DB.tables.player_profile.changed.is_connected(_on_users_changed):
		DB.tables.player_profile.changed.disconnect(_on_users_changed)
	if DB.tables.player_presence.changed.is_connected(_on_users_changed):
		DB.tables.player_presence.changed.disconnect(_on_users_changed)
	if DB.tables.admin_grant.changed.is_connected(_on_users_changed):
		DB.tables.admin_grant.changed.disconnect(_on_users_changed)
	if DB.reducer_result.is_connected(_on_reducer_result):
		DB.reducer_result.disconnect(_on_reducer_result)
	if PlayerSession.session_updated.is_connected(_on_session_updated):
		PlayerSession.session_updated.disconnect(_on_session_updated)

func _refresh_users() -> void:
	var previous_player_id := int(_selected_user.get("player_id", -1))
	users_list.clear()

	var profiles := DB.tables.player_profile.rows()
	profiles.sort_custom(func(a: Dictionary, b: Dictionary) -> bool:
		return String(a.get("username", "")).to_lower() < String(b.get("username", "")).to_lower()
	)

	_selected_user = {}
	for profile in profiles:
		var user := _build_user_summary(profile)
		var online_label := "online" if bool(user.get("online", false)) else "offline"
		var role := String(user.get("admin_role", ""))
		var role_suffix := " - %s" % role if not role.is_empty() else ""
		var label := "%s  #%d  (%s%s)" % [
			String(user.get("username", "")),
			int(user.get("player_id", -1)),
			online_label,
			role_suffix,
		]
		var index := users_list.add_item(label)
		users_list.set_item_metadata(index, user)
		if int(user.get("player_id", -1)) == previous_player_id:
			users_list.select(index)
			_selected_user = user

	if _selected_user.is_empty():
		_update_details({})
	else:
		_update_details(_selected_user)

func _build_user_summary(profile: Dictionary) -> Dictionary:
	var player_id := int(profile.get("player_id", -1))
	var presence := DB.tables.player_presence.find("player_id", player_id)
	var grant := DB.tables.admin_grant.find("player_id", player_id)
	var instance_id := int(presence.get("instance_id", -1)) if presence.has("instance_id") else -1

	return {
		"player_id": player_id,
		"username": String(profile.get("username", "")),
		"identity": String(profile.get("identity", "")),
		"online": bool(presence.get("online", false)),
		"instance_id": instance_id,
		"admin_role": String(grant.get("role", "")),
		"has_admin_grant": not grant.is_empty(),
	}

func _on_user_selected(index: int) -> void:
	_selected_user = users_list.get_item_metadata(index)
	_update_details(_selected_user)
	status_label.text = ""

func _on_grant_pressed() -> void:
	if _selected_user.is_empty():
		_set_status("Select a user before changing permissions.", true)
		return

	var username := String(_selected_user.get("username", ""))
	var role := role_option.get_item_text(role_option.selected)
	if username.is_empty():
		_set_status("Selected user has no username.", true)
		return

	if not DB.reducers.grant_admin(username, role):
		_set_status("Failed to submit permission change reducer.", true)
		return

	_set_status("Granting %s to %s..." % [role, username])

func _on_revoke_pressed() -> void:
	if _selected_user.is_empty():
		_set_status("Select a user before changing permissions.", true)
		return

	var username := String(_selected_user.get("username", ""))
	if username.is_empty():
		_set_status("Selected user has no username.", true)
		return

	if not DB.reducers.revoke_admin(username):
		_set_status("Failed to submit permission revoke reducer.", true)
		return

	_set_status("Revoking admin grant from %s..." % username)

func _on_users_changed(_event_name: String, _old_row: Dictionary, _new_row: Dictionary) -> void:
	_refresh_users()

func _on_session_updated() -> void:
	_update_details(_selected_user)

func _on_reducer_result(reducer_name: String, success: bool, error: String) -> void:
	if reducer_name != "grant_admin" and reducer_name != "revoke_admin":
		return

	if success:
		_set_status("Permission operation completed.")
	else:
		_set_status(error, true)

func _update_details(user: Dictionary) -> void:
	if user.is_empty():
		user_details_label.text = "Select a user to inspect profile, presence, and permissions."
		grant_btn.disabled = true
		revoke_btn.disabled = true
		return

	var can_manage_admins := PlayerSession.admin_role.to_lower() == "owner"
	var admin_role := String(user.get("admin_role", ""))
	var instance_text := "none"
	var instance_id := int(user.get("instance_id", -1))
	if instance_id >= 0:
		instance_text = str(instance_id)

	user_details_label.text = "\n".join([
		"Username: %s" % String(user.get("username", "")),
		"Player ID: %d" % int(user.get("player_id", -1)),
		"Online: %s" % ("yes" if bool(user.get("online", false)) else "no"),
		"Instance ID: %s" % instance_text,
		"Admin Role: %s" % (admin_role if not admin_role.is_empty() else "none"),
		"Identity: %s" % String(user.get("identity", "")),
	])
	grant_btn.disabled = not can_manage_admins
	revoke_btn.disabled = not can_manage_admins or not bool(user.get("has_admin_grant", false))
	if not admin_role.is_empty():
		_select_role(admin_role)

func _select_role(role: String) -> void:
	for i in range(role_option.item_count):
		if role_option.get_item_text(i).to_lower() == role.to_lower():
			role_option.select(i)
			return
	role_option.select(1)

func _set_status(message: String, is_error: bool = false) -> void:
	status_label.text = message
	status_label.modulate = Color(1.0, 0.45, 0.45) if is_error else Color(0.72, 0.95, 0.78)
