extends Node

@onready var loading_scene: LoadingScene = %LoadingScene

var current_scene: Node

# Called when the node enters the scene tree for the first time.
func _ready() -> void:
	change_scene("login_screen")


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
