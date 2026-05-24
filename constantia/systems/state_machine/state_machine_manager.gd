class_name StateMachineManager
extends Node

signal state_changed(from_state: StringName, to_state: StringName)

@export var initial_state: StringName = &""
@export var auto_start: bool = false

var current_state: StateNode
var states: Dictionary = {}
var _context: Dictionary = {}
var _started: bool = false

func _ready() -> void:
	_register_states()
	if auto_start:
		start()

func start(context: Dictionary = {}) -> void:
	_context = context.duplicate()
	_register_states()

	for state_value in states.values():
		var state := state_value as StateNode
		state.setup(self, _context)

	if _started:
		return

	_started = true
	if not String(initial_state).is_empty():
		transition_to(initial_state)

func update(delta: float) -> void:
	if current_state != null:
		current_state.update(delta)

func physics_update(delta: float) -> void:
	if current_state != null:
		current_state.physics_update(delta)

func handle_input(event: InputEvent) -> void:
	if current_state != null:
		current_state.handle_input(event)

func transition_to(state_name: StringName, msg: Dictionary = {}) -> void:
	if not states.has(state_name):
		push_warning("State '%s' not found on %s." % [state_name, name])
		return

	if current_state != null and current_state.name == String(state_name):
		return

	var previous := current_state
	if previous != null:
		previous.exit()
		previous.process_mode = Node.PROCESS_MODE_DISABLED

	current_state = states[state_name]
	current_state.process_mode = Node.PROCESS_MODE_INHERIT
	current_state.enter(msg)

	var previous_name := StringName(previous.name) if previous != null else &""
	state_changed.emit(previous_name, state_name)

func _register_states() -> void:
	states.clear()
	for child in get_children():
		if child is StateNode:
			var state := child as StateNode
			states[StringName(state.name)] = state
			state.process_mode = Node.PROCESS_MODE_DISABLED
