use godot::prelude::*;

mod db;
mod db_custom;

mod module_bindings;
mod stdb;

struct MyExtension;

#[gdextension]
unsafe impl ExtensionLibrary for MyExtension {}
