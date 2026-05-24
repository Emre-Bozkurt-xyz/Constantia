class_name RemoteVisualStateComponent
extends Node

@export var animation_controller: PlayerAnimationController
@export var semantic_animation_map: Dictionary = {}

var semantic_state: StringName = &""

func apply_visual_snapshot(snapshot: Dictionary) -> void:
	for key in ["visual_state", "animation_state", "semantic_state", "emote_state"]:
		if snapshot.has(key):
			apply_semantic_state(StringName(String(snapshot.get(key, ""))))
			return

func apply_semantic_state(state_key: StringName) -> void:
	semantic_state = state_key
	if String(semantic_state).is_empty():
		return

	if animation_controller == null:
		return

	var action_value: Variant
	if semantic_animation_map.has(semantic_state):
		action_value = semantic_animation_map[semantic_state]
	elif semantic_animation_map.has(String(semantic_state)):
		action_value = semantic_animation_map[String(semantic_state)]
	else:
		return

	var action_key := StringName(String(action_value))
	animation_controller.play_semantic_animation(action_key)

func clear_semantic_state() -> void:
	semantic_state = &""

func has_semantic_state() -> bool:
	return not String(semantic_state).is_empty()
