extends DatabaseService

const Domains = preload("res://services/database_domains_generated.gd")

var tables: Domains.TablesDomain
var reducers: Domains.ReducersDomain

func _ready() -> void:
	tables = Domains.TablesDomain.new(self)
	reducers = Domains.ReducersDomain.new(self)
	reducer_result.connect(_on_db_reducer_result)
	table_row_change.connect(_on_db_table_row_change)

func _on_db_reducer_result(reducer_name: String, success: bool, error: String) -> void:
	if reducers != null:
		reducers._dispatch_result(reducer_name, success, error)

func _on_db_table_row_change(table_name: String, event_name: String, old_row: Dictionary, new_row: Dictionary) -> void:
	if tables != null:
		tables._dispatch_row_event(table_name, event_name, old_row, new_row)
