class_name PlayerAnimationController
extends Node

@export var model_controller: CharacterModelController

func _ready() -> void:
	if model_controller == null:
		push_error("PlayerAnimationController on %s requires a CharacterModelController." % name)
		return

	set_locomotion_state(&"idle")

func set_locomotion_state(state_key: StringName) -> void:
	if model_controller == null:
		push_error("PlayerAnimationController on %s cannot play locomotion without a CharacterModelController." % name)
		return

	if not model_controller.has_locomotion(state_key):
		push_error("PlayerAnimationController on %s cannot play unknown locomotion state '%s'." % [name, state_key])
		return

	model_controller.play_locomotion(state_key)

func play_semantic_animation(action_key: StringName) -> void:
	if model_controller == null:
		push_error("PlayerAnimationController on %s cannot play action without a CharacterModelController." % name)
		return

	if not model_controller.has_action(action_key):
		push_error("PlayerAnimationController on %s cannot play unknown action '%s'." % [name, action_key])
		return

	model_controller.play_action(action_key)
