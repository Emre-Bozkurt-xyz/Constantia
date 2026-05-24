class_name CharacterModelController
extends Node

func play_locomotion(_state_key: StringName) -> void:
	push_error("%s must implement play_locomotion(...)." % name)

func play_action(_action_key: StringName) -> void:
	push_error("%s must implement play_action(...)." % name)

func has_locomotion(_state_key: StringName) -> bool:
	return false

func has_action(_action_key: StringName) -> bool:
	return false

func get_attachment_slot(_slot_key: StringName) -> Node3D:
	return null

func has_attachment_slot(slot_key: StringName) -> bool:
	return get_attachment_slot(slot_key) != null

func get_attachment_slot_keys() -> Array[StringName]:
	return []
