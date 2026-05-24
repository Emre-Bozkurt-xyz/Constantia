class_name CosmeticDefinition
extends Resource

@export var cosmetic_key: StringName
@export var display_name: String = ""
@export var attachments: Array[CosmeticAttachment] = []

func get_slot_keys() -> Array[StringName]:
	var slot_keys: Array[StringName] = []
	for attachment in attachments:
		if attachment == null:
			continue
		slot_keys.append(attachment.slot_key)
	return slot_keys
