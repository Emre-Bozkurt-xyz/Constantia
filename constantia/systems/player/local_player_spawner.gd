class_name LocalPlayerSpawner
extends Node3D

@export var local_player_scene: PackedScene
@export var local_container_path: NodePath
@export var default_spawn_path: NodePath
@export var spawn_on_session_ready: bool = true
@export var leave_instance_on_exit: bool = true

var current_player: LocalPlayer

func _ready() -> void:
	PlayerSession.session_ready.connect(_on_session_ready)
	PlayerSession.session_cleared.connect(_on_session_cleared)

	if spawn_on_session_ready and PlayerSession.profile_ready and not is_instance_valid(current_player):
		call_deferred(&"spawn_at_default")

func _exit_tree() -> void:
	if leave_instance_on_exit and DB.is_connected():
		DB.reducers.leave_instance()

	if PlayerSession.session_ready.is_connected(_on_session_ready):
		PlayerSession.session_ready.disconnect(_on_session_ready)
	if PlayerSession.session_cleared.is_connected(_on_session_cleared):
		PlayerSession.session_cleared.disconnect(_on_session_cleared)

func _on_session_ready() -> void:
	if spawn_on_session_ready and not is_instance_valid(current_player):
		spawn_at_default()

func _on_session_cleared() -> void:
	despawn()

func spawn_at_default() -> LocalPlayer:
	var spawn_node := get_node_or_null(default_spawn_path) as Node3D
	var spawn_position := global_position
	var spawn_rotation := global_rotation.y
	if spawn_node != null:
		spawn_position = spawn_node.global_position
		spawn_rotation = spawn_node.global_rotation.y

	return spawn_at(spawn_position, spawn_rotation)

func spawn_at(spawn_position: Vector3, spawn_rotation: float = 0.0) -> LocalPlayer:
	var player := _ensure_player()
	if player == null:
		return null

	player.global_position = spawn_position
	player.rotation.y = spawn_rotation
	var instance_id := int(PlayerSession.presence.get("instance_id", -1))
	if instance_id >= 0:
		DB.reducers.enter_instance_at(instance_id, spawn_position, spawn_rotation)
	else:
		DB.reducers.enter_app_lobby_at(spawn_position, spawn_rotation)
	return player

func despawn() -> void:
	if current_player == null:
		return

	current_player.queue_free()
	current_player = null

func _ensure_player() -> LocalPlayer:
	if is_instance_valid(current_player):
		return current_player

	if local_player_scene == null:
		push_warning("LocalPlayerSpawner requires a local_player_scene.")
		return null

	var container := get_node_or_null(local_container_path)
	if container == null:
		container = self

	var instance := local_player_scene.instantiate()
	if not instance is LocalPlayer:
		push_warning("local_player_scene must instantiate a LocalPlayer.")
		instance.queue_free()
		return null

	current_player = instance
	container.add_child(current_player)
	return current_player
