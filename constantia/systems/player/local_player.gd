class_name LocalPlayer
extends CharacterBody3D

@export var state_machine: StateMachineManager
@export var input_component: PlayerInputComponent
@export var animation_controller: PlayerAnimationController
@export var transform_sync_component: TransformSyncComponent

func _ready() -> void:
	_validate_components()
	if state_machine != null:
		state_machine.start({"actor": self})
	if transform_sync_component != null:
		transform_sync_component.send_transform_if_changed()

func _process(delta: float) -> void:
	if state_machine != null:
		state_machine.update(delta)

func _physics_process(delta: float) -> void:
	if input_component != null:
		input_component.capture()

	if state_machine != null:
		state_machine.physics_update(delta)

func _unhandled_input(event: InputEvent) -> void:
	if state_machine != null:
		state_machine.handle_input(event)

func has_move_input() -> bool:
	return input_component != null and input_component.has_move_input()

func get_move_direction() -> Vector3:
	if input_component == null:
		return Vector3.ZERO

	return input_component.get_move_direction()

func set_locomotion_state(state_key: StringName) -> void:
	if animation_controller != null:
		animation_controller.set_locomotion_state(state_key)

func stop_ground(deceleration: float, gravity: float, delta: float) -> void:
	velocity.x = move_toward(velocity.x, 0.0, deceleration * delta)
	velocity.z = move_toward(velocity.z, 0.0, deceleration * delta)
	_apply_gravity(gravity, delta)
	move_and_slide()
	_emit_transform_changed()

func move_ground(direction: Vector3, speed: float, acceleration: float, gravity: float, delta: float) -> void:
	var target_velocity := direction * speed
	velocity.x = move_toward(velocity.x, target_velocity.x, acceleration * delta)
	velocity.z = move_toward(velocity.z, target_velocity.z, acceleration * delta)

	if direction.length_squared() > 0.0:
		rotation.y = atan2(-direction.x, -direction.z)

	_apply_gravity(gravity, delta)
	move_and_slide()
	_emit_transform_changed()

func _validate_components() -> void:
	if state_machine == null:
		push_error("LocalPlayer requires a StateMachineManager.")
	if input_component == null:
		push_error("LocalPlayer requires a PlayerInputComponent.")
	if animation_controller == null:
		push_error("LocalPlayer requires a PlayerAnimationController.")
	if transform_sync_component == null:
		push_error("LocalPlayer requires a TransformSyncComponent.")

func _apply_gravity(gravity: float, delta: float) -> void:
	if not is_on_floor():
		velocity.y -= gravity * delta
	else:
		velocity.y = 0.0

func _emit_transform_changed() -> void:
	EventBus.emit_local_player_transform_changed(self, global_position, rotation.y)
