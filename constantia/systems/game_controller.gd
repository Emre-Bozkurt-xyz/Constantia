class_name GameController
extends Node

@onready var loading_scene: LoadingScene = %LoadingScene
@onready var admin_panel: AdminPanel = %AdminPanel

var current_scene: Node

func _ready() -> void:
	Global.game_controller = self
	
	change_scene("login_screen")

func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("admin_panel"):
		toggle_admin_panel()
		get_viewport().set_input_as_handled()

func toggle_admin_panel() -> void:
	if admin_panel == null:
		return

	admin_panel.toggle_panel()

func change_scene(scene_name: String):
	loading_scene.enter()
	
	var scene_path = "res://scenes/" + scene_name + ".tscn"
	
	var packed: PackedScene = load(scene_path)
	if packed == null:
		push_error("Scene not found: %s" % scene_path)
		loading_scene.exit()
		return
	var new_scene = packed.instantiate()
	
	# Wait for loading screen to go black
	await loading_scene.entered
	if current_scene:
		current_scene.queue_free()
	
	add_child(new_scene)
	current_scene = new_scene
	
	loading_scene.exit()
