extends Node2D

func _ready() -> void:
	SpacetimeDB.MyModule.db.player.on_insert(on_player_insert)

func on_player_insert():
	pass
