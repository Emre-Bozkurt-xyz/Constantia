class_name InstanceSubscriptionScope
extends Node

@export var subscription_slot: String = "world_instance"
@export var instance_id: int = -1
@export var subscribe_on_ready: bool = true
@export var unsubscribe_on_exit: bool = true

var _subscribed_instance_id: int = -1

func _ready() -> void:
	PlayerSession.session_updated.connect(_on_session_updated)
	if subscribe_on_ready:
		subscribe()

func _exit_tree() -> void:
	if PlayerSession.session_updated.is_connected(_on_session_updated):
		PlayerSession.session_updated.disconnect(_on_session_updated)
	if unsubscribe_on_exit:
		unsubscribe()

func configure(new_instance_id: int, new_slot: String = "world_instance", auto_subscribe: bool = true) -> void:
	if subscription_slot != new_slot and not subscription_slot.is_empty():
		unsubscribe()

	instance_id = new_instance_id
	subscription_slot = new_slot

	if auto_subscribe:
		subscribe()

func subscribe() -> bool:
	var target_instance_id := instance_id
	if target_instance_id < 0 and PlayerSession.profile_ready:
		target_instance_id = int(PlayerSession.presence.get("instance_id", -1))

	if target_instance_id < 0:
		push_warning("InstanceSubscriptionScope requires a non-negative instance_id.")
		return false

	if target_instance_id == _subscribed_instance_id:
		return true

	if _subscribed_instance_id >= 0:
		unsubscribe()

	var subscribed := false
	match subscription_slot:
		"presence":
			subscribed = DB.subscribe_presence_instance(target_instance_id)
		"world_instance":
			subscribed = DB.subscribe_world_instance(target_instance_id)
		_:
			push_warning("Unknown subscription slot: %s" % subscription_slot)
			return false

	if subscribed:
		_subscribed_instance_id = target_instance_id
	return subscribed

func unsubscribe() -> bool:
	if subscription_slot.is_empty():
		return true

	var unsubscribed := DB.unsubscribe_slot(subscription_slot)
	if unsubscribed:
		_subscribed_instance_id = -1
	return unsubscribed

func _on_session_updated() -> void:
	if subscribe_on_ready and instance_id < 0:
		subscribe()
