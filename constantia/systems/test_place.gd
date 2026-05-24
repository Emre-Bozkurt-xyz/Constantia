extends Node3D

@onready var back_to_lobby_btn: Button = %BackToLobbyBtn

func _ready() -> void:
	back_to_lobby_btn.pressed.connect(_on_back_to_lobby_pressed)

func _on_back_to_lobby_pressed() -> void:
	Global.game_controller.change_scene("lobby")
