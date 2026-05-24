class_name RemotePlayer
extends CharacterBody3D

@export var snapshot_interpolation_component: SnapshotInterpolationComponent
@export var visual_state_component: RemoteVisualStateComponent

func _ready() -> void:
	_validate_components()

func apply_presence_snapshot(snapshot: Dictionary) -> void:
	if snapshot_interpolation_component != null:
		snapshot_interpolation_component.apply_presence_snapshot(snapshot)
	if visual_state_component != null:
		visual_state_component.apply_visual_snapshot(snapshot)

func _validate_components() -> void:
	if snapshot_interpolation_component == null:
		push_error("RemotePlayer requires a SnapshotInterpolationComponent.")
	if visual_state_component == null:
		push_error("RemotePlayer requires a RemoteVisualStateComponent.")
