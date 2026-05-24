extends Node

signal local_player_transform_changed(source: Node3D, position: Vector3, rotation_y: float)

func emit_local_player_transform_changed(source: Node3D, position: Vector3, rotation_y: float) -> void:
	local_player_transform_changed.emit(source, position, rotation_y)
