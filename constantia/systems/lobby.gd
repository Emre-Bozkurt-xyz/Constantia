extends Control

@onready var welcome_label: Label = %WelcomeLabel

func _ready() -> void:
	# How to get e.g. the player user name here? 
	welcome_label.text = "Welcome, " + PlayerSession.username
