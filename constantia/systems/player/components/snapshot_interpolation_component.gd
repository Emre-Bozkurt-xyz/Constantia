class_name SnapshotInterpolationComponent
extends Node

@export var body: Node3D
@export var animation_controller: PlayerAnimationController
@export var visual_state_component: RemoteVisualStateComponent
@export var smooth_time: float = 0.1
@export var walk_enter_velocity_threshold: float = 0.08
@export var walk_exit_velocity_threshold: float = 0.03
@export var target_position_epsilon: float = 0.01

var _target_position: Vector3 = Vector3.ZERO
var _target_rotation: float = 0.0
var _previous_position: Vector3 = Vector3.ZERO
var _has_snapshot: bool = false
var _reported_missing_body: bool = false
var _locomotion_state: StringName = &"idle"

func _ready() -> void:
	if not _require_body():
		return

	_target_position = body.global_position
	_target_rotation = body.rotation.y
	_previous_position = body.global_position

func _physics_process(delta: float) -> void:
	if not _require_body() or not _has_snapshot:
		return

	if smooth_time <= 0.0:
		body.global_position = _target_position
		body.rotation.y = _target_rotation
	else:
		var t: float = clamp(delta / smooth_time, 0.0, 1.0)
		body.global_position = body.global_position.lerp(_target_position, t)
		body.rotation.y = lerp_angle(body.rotation.y, _target_rotation, t)

	_update_locomotion_animation(delta)

func apply_presence_snapshot(snapshot: Dictionary) -> void:
	if not _require_body():
		return

	var position_value: Variant = snapshot.get("position", body.global_position)
	if position_value is Vector3:
		_target_position = position_value
	else:
		push_warning("SnapshotInterpolationComponent expected Vector3 position, got %s." % typeof(position_value))

	_target_rotation = float(snapshot.get("rotation", body.rotation.y))

	if not _has_snapshot:
		body.global_position = _target_position
		body.rotation.y = _target_rotation
		_previous_position = body.global_position
		_has_snapshot = true

func _update_locomotion_animation(delta: float) -> void:
	if animation_controller == null:
		return

	if visual_state_component != null and visual_state_component.has_semantic_state():
		_previous_position = body.global_position
		return

	var distance := body.global_position.distance_to(_previous_position)
	_previous_position = body.global_position
	if delta <= 0.0:
		return

	var velocity := distance / delta
	var target_distance := body.global_position.distance_to(_target_position)
	if _locomotion_state == &"idle":
		if velocity > walk_enter_velocity_threshold and target_distance > target_position_epsilon:
			_set_locomotion_state(&"walk")
	else:
		if velocity < walk_exit_velocity_threshold or target_distance <= target_position_epsilon:
			_set_locomotion_state(&"idle")

func _set_locomotion_state(state_key: StringName) -> void:
	if _locomotion_state == state_key:
		return

	_locomotion_state = state_key
	animation_controller.set_locomotion_state(_locomotion_state)

func _require_body() -> bool:
	if body != null:
		return true

	if not _reported_missing_body:
		_reported_missing_body = true
		push_error("SnapshotInterpolationComponent on %s requires a Node3D body." % name)

	return false
