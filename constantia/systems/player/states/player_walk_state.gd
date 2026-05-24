class_name PlayerWalkState
extends PlayerState

@export var speed: float = 2.5
@export var acceleration: float = 24.0
@export var gravity: float = 18.0

func enter(_msg: Dictionary = {}) -> void:
	if player != null:
		player.set_locomotion_state(&"walk")

func physics_update(delta: float) -> void:
	if player == null:
		return

	var direction := player.get_move_direction()
	if direction.length_squared() <= 0.0:
		transition_to(&"Idle")
		return

	player.move_ground(direction, speed, acceleration, gravity, delta)
