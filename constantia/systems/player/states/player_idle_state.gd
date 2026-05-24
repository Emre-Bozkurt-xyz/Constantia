class_name PlayerIdleState
extends PlayerState

@export var gravity: float = 18.0
@export var deceleration: float = 20.0

func enter(_msg: Dictionary = {}) -> void:
	if player != null:
		player.set_locomotion_state(&"idle")

func physics_update(delta: float) -> void:
	if player == null:
		return

	if player.has_move_input():
		transition_to(&"Walk")
		return

	player.stop_ground(deceleration, gravity, delta)
