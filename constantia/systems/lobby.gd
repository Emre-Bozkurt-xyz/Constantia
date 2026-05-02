extends Control

@onready var welcome_label: Label = %WelcomeLabel
@onready var logout_btn: Button = %LogoutBtn

func _ready() -> void:
	logout_btn.pressed.connect(_on_logout_pressed)
	welcome_label.text = "Welcome, " + PlayerSession.username


func _on_logout_pressed():
	Auth.logout()
	Global.game_controller.change_scene("login_screen")
