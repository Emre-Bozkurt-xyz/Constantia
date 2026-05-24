class_name PlayerInputComponent
extends Node

signal move_direction_changed(direction: Vector3)

@export var enabled: bool = true
@export var left_action: StringName = &"move_left"
@export var right_action: StringName = &"move_right"
@export var forward_action: StringName = &"move_forward"
@export var back_action: StringName = &"move_back"

var raw_move_input: Vector2 = Vector2.ZERO
var move_direction: Vector3 = Vector3.ZERO

func capture() -> void:
	if not enabled:
		_set_move_direction(Vector3.ZERO)
		raw_move_input = Vector2.ZERO
		return

	raw_move_input = Input.get_vector(left_action, right_action, forward_action, back_action)
	var direction := Vector3(raw_move_input.x, 0.0, raw_move_input.y)
	if direction.length_squared() > 0.0:
		direction = direction.normalized()

	_set_move_direction(direction)

func has_move_input() -> bool:
	return move_direction.length_squared() > 0.0

func get_move_direction() -> Vector3:
	return move_direction

func _set_move_direction(direction: Vector3) -> void:
	if move_direction.distance_squared_to(direction) <= 0.000001:
		return

	move_direction = direction
	move_direction_changed.emit(move_direction)
