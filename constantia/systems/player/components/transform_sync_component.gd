class_name TransformSyncComponent
extends Node

@export var body: Node3D
@export var enabled: bool = true

var _last_sent_position: Vector3 = Vector3(INF, INF, INF)
var _last_sent_rotation: float = INF
var _reported_missing_body: bool = false

func _ready() -> void:
	EventBus.local_player_transform_changed.connect(_on_local_player_transform_changed)

func _exit_tree() -> void:
	if EventBus.local_player_transform_changed.is_connected(_on_local_player_transform_changed):
		EventBus.local_player_transform_changed.disconnect(_on_local_player_transform_changed)

func send_transform_if_changed() -> void:
	if not enabled:
		return

	if not _require_body():
		return

	if body.global_position == _last_sent_position and is_equal_approx(body.rotation.y, _last_sent_rotation):
		return

	_last_sent_position = body.global_position
	_last_sent_rotation = body.rotation.y
	DB.reducers.update_transform(body.global_position, body.rotation.y)

func _on_local_player_transform_changed(source: Node3D, _position: Vector3, _rotation_y: float) -> void:
	if source != body:
		return

	send_transform_if_changed()

func _require_body() -> bool:
	if body != null:
		return true

	if not _reported_missing_body:
		_reported_missing_body = true
		push_error("TransformSyncComponent on %s requires a Node3D body." % name)

	return false
