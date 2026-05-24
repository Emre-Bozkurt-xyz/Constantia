class_name PlayerState
extends StateNode

var player: LocalPlayer

func setup(machine: StateMachineManager, context: Dictionary = {}) -> void:
	super.setup(machine, context)
	player = actor as LocalPlayer
	_validate_components()

func _validate_components() -> void:
	if player == null:
		push_error("%s requires a LocalPlayer actor." % name)
