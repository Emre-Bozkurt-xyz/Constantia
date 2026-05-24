class_name CosmeticsComponent
extends Node

signal cosmetic_equipped(cosmetic_key: StringName)
signal cosmetic_unequipped(cosmetic_key: StringName)
signal slot_changed(slot_key: StringName)

@export var model_controller: CharacterModelController
@export var initial_cosmetics: Array[CosmeticDefinition] = []

var _equipped_nodes_by_slot: Dictionary = {}
var _equipped_slots_by_cosmetic: Dictionary = {}

func _ready() -> void:
	if model_controller == null:
		push_error("CosmeticsComponent requires a CharacterModelController.")
		return

	for definition in initial_cosmetics:
		equip(definition)

func equip(definition: CosmeticDefinition) -> void:
	if definition == null:
		push_error("CosmeticsComponent cannot equip a null CosmeticDefinition.")
		return

	if definition.cosmetic_key == &"":
		push_error("CosmeticDefinition requires a cosmetic_key.")
		return

	if model_controller == null:
		push_error("CosmeticsComponent requires a CharacterModelController before equipping '%s'." % definition.cosmetic_key)
		return

	if not _can_equip(definition):
		return

	unequip(definition.cosmetic_key)

	var equipped_slots: Array[StringName] = []
	for attachment in definition.attachments:
		if attachment == null:
			continue

		_replace_slot_attachment(attachment)
		equipped_slots.append(attachment.slot_key)

	_equipped_slots_by_cosmetic[definition.cosmetic_key] = equipped_slots
	cosmetic_equipped.emit(definition.cosmetic_key)

func unequip(cosmetic_key: StringName) -> void:
	if not _equipped_slots_by_cosmetic.has(cosmetic_key):
		return

	var slots: Array = _equipped_slots_by_cosmetic[cosmetic_key]
	for slot_key in slots:
		unequip_slot(slot_key)

	_equipped_slots_by_cosmetic.erase(cosmetic_key)
	cosmetic_unequipped.emit(cosmetic_key)

func unequip_slot(slot_key: StringName) -> void:
	if not _equipped_nodes_by_slot.has(slot_key):
		return

	var existing := _equipped_nodes_by_slot[slot_key] as Node
	_equipped_nodes_by_slot.erase(slot_key)

	if existing != null and is_instance_valid(existing):
		if existing.get_parent() != null:
			existing.get_parent().remove_child(existing)
		existing.queue_free()

	slot_changed.emit(slot_key)

func clear() -> void:
	for slot_key in _equipped_nodes_by_slot.keys().duplicate():
		unequip_slot(slot_key)
	_equipped_slots_by_cosmetic.clear()

func has_equipped_slot(slot_key: StringName) -> bool:
	return _equipped_nodes_by_slot.has(slot_key)

func _can_equip(definition: CosmeticDefinition) -> bool:
	if definition.attachments.is_empty():
		push_error("CosmeticDefinition '%s' has no attachments." % definition.cosmetic_key)
		return false

	var valid_attachment_count := 0
	var seen_slots: Dictionary = {}
	for attachment in definition.attachments:
		if attachment == null:
			continue

		valid_attachment_count += 1
		if attachment.slot_key == &"":
			push_error("CosmeticDefinition '%s' has an attachment with no slot_key." % definition.cosmetic_key)
			return false

		if seen_slots.has(attachment.slot_key):
			push_error("CosmeticDefinition '%s' has duplicate attachment slot '%s'." % [definition.cosmetic_key, attachment.slot_key])
			return false
		seen_slots[attachment.slot_key] = true

		if attachment.scene == null:
			push_error("CosmeticDefinition '%s' slot '%s' has no scene." % [definition.cosmetic_key, attachment.slot_key])
			return false

		if not model_controller.has_attachment_slot(attachment.slot_key):
			push_error("Model '%s' does not expose cosmetic slot '%s' for '%s'. Available slots: %s" % [
				model_controller.name,
				attachment.slot_key,
				definition.cosmetic_key,
				model_controller.get_attachment_slot_keys(),
			])
			return false

	if valid_attachment_count == 0:
		push_error("CosmeticDefinition '%s' has no valid attachments." % definition.cosmetic_key)
		return false

	return true

func _replace_slot_attachment(attachment: CosmeticAttachment) -> void:
	unequip_slot(attachment.slot_key)

	var slot := model_controller.get_attachment_slot(attachment.slot_key)
	if slot == null:
		return

	var instance := attachment.scene.instantiate() as Node3D
	if instance == null:
		push_error("Cosmetic scene for slot '%s' must instantiate a Node3D root." % attachment.slot_key)
		return

	slot.add_child(instance)
	instance.transform = attachment.local_transform
	_equipped_nodes_by_slot[attachment.slot_key] = instance
	slot_changed.emit(attachment.slot_key)
