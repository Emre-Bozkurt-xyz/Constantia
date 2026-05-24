class_name ChibiModelController
extends CharacterModelController

@export var animation_player: AnimationPlayer
@export var animation_tree: AnimationTree
@export var locomotion_blend_parameter: String = "parameters/blend_position"
@export_range(0.0, 1.0, 0.01) var idle_blend_position: float = 0.0
@export_range(0.0, 1.0, 0.01) var walk_blend_position: float = 1.0
@export_range(0.0, 1.0, 0.01) var blend_smoothing: float = 0.12
@export var disable_collision_shapes: bool = true
@export var attachment_slot_paths: Dictionary = {}

var _current_locomotion_state: StringName = &""
var _current_blend_position: float = 0.0
var _target_blend_position: float = 0.0
var _locomotion_blends: Dictionary = {}
var _attachment_slots: Dictionary = {}
var _reported_missing_tree: bool = false

func _ready() -> void:
	_locomotion_blends = {
		&"idle": idle_blend_position,
		&"walk": walk_blend_position,
	}
	_resolve_attachment_slots()
	_validate_locomotion()
	if disable_collision_shapes:
		_disable_collision_shapes()
	play_locomotion(&"idle")

func _process(delta: float) -> void:
	if not _require_tree():
		return

	if blend_smoothing <= 0.0:
		_current_blend_position = _target_blend_position
	else:
		var t: float = clamp(delta / blend_smoothing, 0.0, 1.0)
		_current_blend_position = lerpf(_current_blend_position, _target_blend_position, t)

	animation_tree.set(locomotion_blend_parameter, _current_blend_position)

func play_locomotion(state_key: StringName) -> void:
	if _current_locomotion_state == state_key:
		return

	if not has_locomotion(state_key):
		push_error("ChibiModelController does not have locomotion state '%s'." % state_key)
		return

	if not _require_tree():
		return

	_current_locomotion_state = state_key
	_target_blend_position = float(_locomotion_blends[state_key])

func play_action(action_key: StringName) -> void:
	push_error("ChibiModelController does not have action '%s' registered yet." % action_key)

func has_locomotion(state_key: StringName) -> bool:
	return _locomotion_blends.has(state_key)

func has_action(_action_key: StringName) -> bool:
	return false

func get_attachment_slot(slot_key: StringName) -> Node3D:
	if _attachment_slots.is_empty() and not attachment_slot_paths.is_empty():
		_resolve_attachment_slots()

	return _attachment_slots.get(slot_key) as Node3D

func has_attachment_slot(slot_key: StringName) -> bool:
	return get_attachment_slot(slot_key) != null

func get_attachment_slot_keys() -> Array[StringName]:
	var keys: Array[StringName] = []
	for key in _attachment_slots.keys():
		keys.append(key)
	return keys

func _validate_locomotion() -> void:
	if animation_player == null:
		push_error("ChibiModelController requires animation_player.")
		return

	if not animation_player.has_animation(&"Idle") or not animation_player.has_animation(&"Walk"):
		push_error("ChibiModelController expected Idle and Walk clips. Available: %s" % animation_player.get_animation_list())
		return

	_set_looping(&"Idle")
	_set_looping(&"Walk")

	if not _require_tree():
		return

	animation_tree.anim_player = animation_tree.get_path_to(animation_player)
	animation_tree.active = true
	_current_blend_position = idle_blend_position
	_target_blend_position = idle_blend_position
	animation_tree.set(locomotion_blend_parameter, _current_blend_position)

func _set_looping(animation_name: StringName) -> void:
	var animation := animation_player.get_animation(animation_name)
	if animation != null:
		animation.loop_mode = Animation.LOOP_LINEAR

func _require_tree() -> bool:
	if animation_tree != null:
		return true

	if not _reported_missing_tree:
		_reported_missing_tree = true
		push_error("ChibiModelController requires animation_tree.")

	return false

func _disable_collision_shapes() -> void:
	for child in find_children("*", "CollisionShape3D", true, false):
		var collision_shape := child as CollisionShape3D
		if collision_shape != null:
			collision_shape.disabled = true

func _resolve_attachment_slots() -> void:
	_attachment_slots.clear()

	for raw_key in attachment_slot_paths.keys():
		var slot_key := StringName(str(raw_key))
		var node_path := _slot_path_from_value(attachment_slot_paths[raw_key])
		if str(node_path).is_empty():
			push_error("ChibiModelController attachment slot '%s' has an empty NodePath." % slot_key)
			continue

		var node := get_node_or_null(node_path)
		if node == null:
			push_error("ChibiModelController could not resolve attachment slot '%s' at '%s'." % [slot_key, node_path])
			continue

		var slot := node as Node3D
		if slot == null:
			push_error("ChibiModelController attachment slot '%s' must resolve to a Node3D." % slot_key)
			continue

		_attachment_slots[slot_key] = slot

func _slot_path_from_value(value: Variant) -> NodePath:
	if value is NodePath:
		return value

	if value is String or value is StringName:
		return NodePath(str(value))

	return NodePath("")
