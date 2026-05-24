class_name PlayerPresenceManager
extends Node3D

enum SpawnMode {
	SAME_INSTANCE,
	SAME_PARTY,
	APP_LOBBY,
	CUSTOM_SPACE,
	ALL_ONLINE,
}

const APP_LOBBY_SPACE_KEY := "app_lobby"

@export var spawn_mode: SpawnMode = SpawnMode.SAME_INSTANCE
@export var custom_space_key: String = ""
@export var include_local_player: bool = false
@export var only_online: bool = true
@export var remote_player_scene: PackedScene
@export var remote_container_path: NodePath

var _remote_container: Node
var _remote_players: Dictionary = {}

func _ready() -> void:
	_remote_container = get_node_or_null(remote_container_path) if not remote_container_path.is_empty() else self

	DB.tables.player_presence.added.connect(_on_presence_added)
	DB.tables.player_presence.updated.connect(_on_presence_updated)
	DB.tables.player_presence.removed.connect(_on_presence_removed)
	PlayerSession.session_ready.connect(_on_session_ready)

	if PlayerSession.profile_ready:
		_refresh_from_snapshot()

func _on_session_ready() -> void:
	_refresh_from_snapshot()

func _refresh_from_snapshot() -> void:
	for row in DB.tables.player_presence.rows():
		_sync_presence(row)
	_prune_out_of_scope()

func _on_presence_added(row: Dictionary) -> void:
	if _is_local_presence_row(row):
		_refresh_from_snapshot()
		return

	_sync_presence(row)

func _on_presence_updated(_old_row: Dictionary, new_row: Dictionary) -> void:
	if _is_local_presence_row(new_row):
		_refresh_from_snapshot()
		return

	_sync_presence(new_row)

func _on_presence_removed(row: Dictionary) -> void:
	var player_id := int(row.get("player_id", -1))
	_despawn_player(player_id)

func _sync_presence(row: Dictionary) -> void:
	if not _should_spawn(row):
		var player_id := int(row.get("player_id", -1))
		_despawn_player(player_id)
		return

	var node := _ensure_remote(row)
	if node != null:
		node.apply_presence_snapshot(row)

func _should_spawn(row: Dictionary) -> bool:
	if not PlayerSession.profile_ready:
		return false

	var player_id := int(row.get("player_id", -1))
	if player_id < 0:
		return false

	if not include_local_player and player_id == PlayerSession.player_id:
		return false

	if only_online and not bool(row.get("online", false)):
		return false

	match spawn_mode:
		SpawnMode.SAME_INSTANCE:
			return _is_same_instance(row)
		SpawnMode.SAME_PARTY:
			return _is_same_party(row)
		SpawnMode.APP_LOBBY:
			return _matches_space_key(row, APP_LOBBY_SPACE_KEY)
		SpawnMode.CUSTOM_SPACE:
			if custom_space_key.is_empty():
				return false
			return _matches_space_key(row, custom_space_key)
		SpawnMode.ALL_ONLINE:
			return true

	return false

func _is_same_instance(row: Dictionary) -> bool:
	var local_presence := PlayerSession.presence
	if local_presence.is_empty():
		return false

	var local_instance_id := int(local_presence.get("instance_id", -1))
	if local_instance_id < 0:
		return false

	var row_instance_id := int(row.get("instance_id", -1))
	return row_instance_id == local_instance_id

func _is_same_party(row: Dictionary) -> bool:
	var party_id := _local_party_id()
	if party_id < 0:
		return false

	var row_player_id := int(row.get("player_id", -1))
	if row_player_id < 0:
		return false

	var row_party := DB.tables.party_member.find("player_id", row_player_id)
	if row_party.is_empty():
		return false

	return int(row_party.get("party_id", -1)) == party_id

func _local_party_id() -> int:
	var local_player_id := PlayerSession.player_id
	if local_player_id < 0:
		return -1

	var local_party := DB.tables.party_member.find("player_id", local_player_id)
	if local_party.is_empty():
		return -1

	return int(local_party.get("party_id", -1))

func _matches_space_key(row: Dictionary, space_key: String) -> bool:
	var instance_id := int(row.get("instance_id", -1))
	if instance_id < 0:
		return false

	var instance := DB.tables.world_instance.find("instance_id", instance_id)
	if instance.is_empty():
		return false

	var space_id := int(instance.get("space_id", -1))
	if space_id < 0:
		return false

	var space := DB.tables.space_definition.find("space_id", space_id)
	if space.is_empty():
		return false

	return String(space.get("key", "")) == space_key

func _ensure_remote(row: Dictionary) -> RemotePlayer:
	var player_id := int(row.get("player_id", -1))
	if player_id < 0:
		return null

	if _remote_players.has(player_id):
		return _remote_players[player_id]

	if remote_player_scene == null:
		push_warning("Remote player scene not assigned.")
		return null

	var instance: Node = remote_player_scene.instantiate()
	instance.name = "RemotePlayer_%d" % player_id
	_remote_container.add_child(instance)
	_remote_players[player_id] = instance
	return instance

func _despawn_player(player_id: int) -> void:
	if not _remote_players.has(player_id):
		return

	var node: Node = _remote_players[player_id]
	_remote_players.erase(player_id)
	if node != null:
		node.queue_free()

func _prune_out_of_scope() -> void:
	var ids := _remote_players.keys()
	for player_id in ids:
		var presence := DB.tables.player_presence.find("player_id", player_id)
		if presence.is_empty() or not _should_spawn(presence):
			_despawn_player(player_id)

func _is_local_presence_row(row: Dictionary) -> bool:
	var row_player_id := int(row.get("player_id", -1))
	return PlayerSession.profile_ready and row_player_id == PlayerSession.player_id
