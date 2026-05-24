class_name StateNode
extends Node

var state_machine: StateMachineManager
var actor: Node

func setup(machine: StateMachineManager, context: Dictionary = {}) -> void:
	state_machine = machine
	actor = context.get("actor") as Node

func enter(_msg: Dictionary = {}) -> void:
	pass

func exit() -> void:
	pass

func update(_delta: float) -> void:
	pass

func physics_update(_delta: float) -> void:
	pass

func handle_input(_event: InputEvent) -> void:
	pass

func transition_to(state_name: StringName, msg: Dictionary = {}) -> void:
	if state_machine != null:
		state_machine.transition_to(state_name, msg)
