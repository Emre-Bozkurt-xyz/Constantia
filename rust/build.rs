use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone)]
struct ReducerArg {
    name: String,
    kind: String,
}

#[derive(Debug, Clone)]
struct ReducerSpec {
    name: String,
    args: Vec<ReducerArg>,
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let module_bindings_dir = manifest_dir.join("src/module_bindings");
    let base_methods_path = manifest_dir.join("src/db_api_base_methods.rs");
    let custom_methods_path = manifest_dir.join("src/db_api_custom_methods.rs");
    let domains_gd_path = manifest_dir
        .parent()
        .expect("workspace root")
        .join("constantia/services/database_domains_generated.gd");
    let mod_rs = module_bindings_dir.join("mod.rs");

    println!("cargo:rerun-if-changed={}", mod_rs.display());
    println!("cargo:rerun-if-changed={}", base_methods_path.display());
    println!("cargo:rerun-if-changed={}", custom_methods_path.display());

    let mod_contents = fs::read_to_string(&mod_rs).expect("read module_bindings/mod.rs");

    let tables = parse_table_names(&mod_contents);
    let reducers = parse_reducer_names(&mod_contents);

    for table in &tables {
        println!(
            "cargo:rerun-if-changed={}",
            module_bindings_dir
                .join(format!("{}_table.rs", table))
                .display()
        );
        println!(
            "cargo:rerun-if-changed={}",
            module_bindings_dir
                .join(format!("{}_type.rs", table))
                .display()
        );
    }
    for reducer in &reducers {
        println!(
            "cargo:rerun-if-changed={}",
            module_bindings_dir
                .join(format!("{}_reducer.rs", reducer))
                .display()
        );
    }

    let unique_keys = tables
        .iter()
        .map(|table| {
            (
                table.clone(),
                parse_unique_keys(&module_bindings_dir.join(format!("{}_table.rs", table))),
            )
        })
        .collect::<BTreeMap<_, _>>();

    let table_has_update = tables
        .iter()
        .map(|table| {
            (
                table.clone(),
                table_supports_update(&module_bindings_dir.join(format!("{}_table.rs", table))),
            )
        })
        .collect::<BTreeMap<_, _>>();

    let table_field_types = tables
        .iter()
        .map(|table| {
            (
                table.clone(),
                parse_table_field_types(&module_bindings_dir.join(format!("{}_type.rs", table))),
            )
        })
        .collect::<BTreeMap<_, _>>();

    let reducer_specs = reducers
        .iter()
        .filter_map(|reducer| parse_reducer_spec(&module_bindings_dir, reducer))
        .collect::<Vec<_>>();

    let base_methods = fs::read_to_string(&base_methods_path).expect("read db_api_base_methods.rs");
    let custom_methods = fs::read_to_string(&custom_methods_path).unwrap_or_default();
    let auto_methods = render_godot_api(&tables, &reducers, &unique_keys);

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let generated_path = out_dir.join("db_schema_generated.rs");
    write_if_changed(
        &generated_path,
        render_generated(
            &tables,
            &reducers,
            &unique_keys,
            &table_field_types,
            &table_has_update,
        ),
    );

    let reducer_registry_path = out_dir.join("reducer_registry_generated.rs");
    write_if_changed(
        &reducer_registry_path,
        render_reducer_registry(&reducer_specs),
    );

    let godot_api_path = out_dir.join("db_godot_api_impl_generated.rs");
    write_if_changed(
        &godot_api_path,
        render_godot_api_impl(
            base_methods.as_str(),
            auto_methods.as_str(),
            custom_methods.as_str(),
        ),
    );

    write_if_changed(
        &domains_gd_path,
        render_domains_gd(&tables, &unique_keys, &reducer_specs),
    );
}

fn write_if_changed(path: &PathBuf, contents: String) {
    if fs::read_to_string(path).is_ok_and(|existing| existing == contents) {
        return;
    }

    fs::write(path, contents).unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
}

fn parse_table_names(contents: &str) -> Vec<String> {
    contents
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub mod "))
        .filter_map(|rest| rest.strip_suffix(';'))
        .filter_map(|name| name.strip_suffix("_table"))
        .map(str::to_string)
        .collect()
}

fn parse_reducer_names(contents: &str) -> Vec<String> {
    contents
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub use "))
        .filter_map(|rest| rest.split_once("::"))
        .filter_map(|(module_path, reducer_name)| {
            if module_path.ends_with("_reducer") {
                Some(reducer_name.trim_end_matches(';').to_string())
            } else {
                None
            }
        })
        .collect()
}

fn parse_unique_keys(path: &PathBuf) -> Vec<String> {
    let contents = fs::read_to_string(path).unwrap_or_default();
    let mut keys = Vec::new();
    let mut next_fn_is_unique = false;

    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.contains("unique index") {
            next_fn_is_unique = true;
            continue;
        }

        if next_fn_is_unique {
            if let Some(rest) = trimmed.strip_prefix("pub fn ") {
                if let Some((name, _)) = rest.split_once('(') {
                    keys.push(name.to_string());
                }
                next_fn_is_unique = false;
            }
        }
    }

    keys
}

fn parse_table_field_types(path: &PathBuf) -> BTreeMap<String, String> {
    let contents = fs::read_to_string(path).unwrap_or_default();
    let mut fields = BTreeMap::new();
    let mut in_struct = false;

    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("pub struct ") && trimmed.ends_with("{") {
            in_struct = true;
            continue;
        }
        if in_struct && trimmed == "}" {
            break;
        }
        if in_struct && trimmed.starts_with("pub ") {
            let Some((name_part, ty_part)) = trimmed.trim_start_matches("pub ").split_once(':')
            else {
                continue;
            };
            let field_name = name_part.trim().to_string();
            let field_type = ty_part.trim().trim_end_matches(',').to_string();
            fields.insert(field_name, field_type);
        }
    }

    fields
}

fn table_supports_update(path: &PathBuf) -> bool {
    let contents = fs::read_to_string(path).unwrap_or_default();
    contents.contains("TableWithPrimaryKey")
}

fn table_struct_name(table: &str) -> String {
    table
        .split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join("")
}

fn render_generated(
    tables: &[String],
    reducers: &[String],
    unique_keys: &BTreeMap<String, Vec<String>>,
    table_field_types: &BTreeMap<String, BTreeMap<String, String>>,
    table_has_update: &BTreeMap<String, bool>,
) -> String {
    let mut out = String::new();
    out.push_str("// AUTOGENERATED FILE. DO NOT EDIT.\n\n");

    out.push_str("pub(crate) const TABLE_NAMES: &[&str] = &[\n");
    for table in tables {
        out.push_str(&format!("    \"{}\",\n", table));
    }
    out.push_str("];\n\n");

    out.push_str("pub(crate) const REDUCER_NAMES: &[&str] = &[\n");
    for reducer in reducers {
        out.push_str(&format!("    \"{}\",\n", reducer));
    }
    out.push_str("];\n\n");

    out.push_str("pub(crate) const TABLE_UNIQUE_KEYS: &[(&str, &[&str])] = &[\n");
    for table in tables {
        let keys = unique_keys.get(table).cloned().unwrap_or_default();
        out.push_str(&format!("    (\"{}\", &[", table));
        for (index, key) in keys.iter().enumerate() {
            if index > 0 {
                out.push_str(", ");
            }
            out.push_str(&format!("\"{}\"", key));
        }
        out.push_str("]),\n");
    }
    out.push_str("];\n\n");

    out.push_str("pub(crate) fn generated_get_table_snapshot(service: &DatabaseService, table: &str) -> Array<Dictionary<Variant, Variant>> {\n");
    out.push_str("    match table {\n");
    for table in tables {
        out.push_str(&format!(
            "        \"{}\" => generated_snapshot_{}(service),\n",
            table, table
        ));
    }
    out.push_str("        _ => Array::<Dictionary<Variant, Variant>>::new(),\n");
    out.push_str("    }\n");
    out.push_str("}\n\n");

    out.push_str("pub(crate) fn generated_query_table(service: &DatabaseService, table: &str, key: &str, value: &Variant) -> Array<Dictionary<Variant, Variant>> {\n");
    out.push_str("    match table {\n");
    for table in tables {
        out.push_str(&format!(
            "        \"{}\" => generated_query_{}(service, key, value),\n",
            table, table
        ));
    }
    out.push_str("        _ => Array::<Dictionary<Variant, Variant>>::new(),\n");
    out.push_str("    }\n");
    out.push_str("}\n\n");

    out.push_str(
        "pub(crate) fn generated_register_callbacks(ctx: &DbConnection, tx: Sender<DbEvent>) {\n",
    );
    for table in tables {
        let row_ty = table_struct_name(table);
        let has_update = table_has_update.get(table).copied().unwrap_or(false);
        if has_update {
            out.push_str("    stdb_register_table_callbacks!(\n");
        } else {
            out.push_str("    stdb_register_table_callbacks_no_update!(\n");
        }
        out.push_str("        ctx,\n");
        out.push_str("        tx,\n");
        out.push_str(&format!("        {},\n", table));
        out.push_str(&format!("        {},\n", row_ty));
        if table == "player_presence" {
            out.push_str("        |event: &EventContext, row: &PlayerPresence| serialize_player_presence(event, row),\n");
        } else {
            out.push_str(&format!(
                "        |_ctx: &EventContext, row: &{}| generated_payload_{}(row),\n",
                row_ty, table
            ));
        }
        out.push_str("        send_table_row\n");
        out.push_str("    );\n");
    }
    out.push_str("}\n\n");

    for table in tables {
        let struct_name = table_struct_name(table);
        let field_types = table_field_types.get(table).cloned().unwrap_or_default();

        if table != "player_presence" {
            out.push_str(&format!(
                "fn generated_payload_{}(row: &{}) -> Vec<(String, DbValue)> {{\n",
                table, struct_name
            ));
            out.push_str("    let mut payload = Vec::<(String, DbValue)>::new();\n");
            for (field, ty) in &field_types {
                if ty == "String" {
                    out.push_str(&format!(
                        "    payload.push((\"{}\".to_string(), DbValue::Str(row.{}.clone())));\n",
                        field, field
                    ));
                } else if ty == "bool" {
                    out.push_str(&format!(
                        "    payload.push((\"{}\".to_string(), DbValue::Bool(row.{})));\n",
                        field, field
                    ));
                } else if ty == "u64" {
                    out.push_str(&format!(
                        "    payload.push((\"{}\".to_string(), DbValue::I64(u64_to_i64(row.{}))));\n",
                        field, field
                    ));
                } else if ty == "u32" {
                    out.push_str(&format!(
                        "    payload.push((\"{}\".to_string(), DbValue::I64(row.{} as i64)));\n",
                        field, field
                    ));
                } else if ty == "i64" {
                    out.push_str(&format!(
                        "    payload.push((\"{}\".to_string(), DbValue::I64(row.{})));\n",
                        field, field
                    ));
                } else if ty == "i32" {
                    out.push_str(&format!(
                        "    payload.push((\"{}\".to_string(), DbValue::I64(row.{} as i64)));\n",
                        field, field
                    ));
                } else if ty == "f64" {
                    out.push_str(&format!(
                        "    payload.push((\"{}\".to_string(), DbValue::F64(row.{})));\n",
                        field, field
                    ));
                } else if ty == "f32" {
                    out.push_str(&format!(
                        "    payload.push((\"{}\".to_string(), DbValue::F64(row.{} as f64)));\n",
                        field, field
                    ));
                } else if ty.ends_with("Identity") {
                    out.push_str(&format!(
                        "    payload.push((\"{}\".to_string(), DbValue::Str(row.{}.to_hex().to_string())));\n",
                        field, field
                    ));
                } else if ty.ends_with("Vector3") {
                    out.push_str(&format!(
                        "    payload.push((\"{}\".to_string(), DbValue::Vec3 {{ x: row.{}.x, y: row.{}.y, z: row.{}.z }}));\n",
                        field, field, field, field
                    ));
                } else if ty == "Option<u64>" {
                    out.push_str(&format!(
                        "    if let Some(value) = row.{} {{ payload.push((\"{}\".to_string(), DbValue::I64(u64_to_i64(value)))); }}\n",
                        field, field
                    ));
                } else if ty == "Option<u32>" {
                    out.push_str(&format!(
                        "    if let Some(value) = row.{} {{ payload.push((\"{}\".to_string(), DbValue::I64(value as i64))); }}\n",
                        field, field
                    ));
                } else if ty == "Option<i64>" {
                    out.push_str(&format!(
                        "    if let Some(value) = row.{} {{ payload.push((\"{}\".to_string(), DbValue::I64(value))); }}\n",
                        field, field
                    ));
                } else if ty == "Option<i32>" {
                    out.push_str(&format!(
                        "    if let Some(value) = row.{} {{ payload.push((\"{}\".to_string(), DbValue::I64(value as i64))); }}\n",
                        field, field
                    ));
                } else {
                    out.push_str(&format!(
                        "    payload.push((\"{}\".to_string(), DbValue::Str(format!(\"{{:?}}\", row.{}))));\n",
                        field, field
                    ));
                }
            }
            out.push_str("    payload\n");
            out.push_str("}\n\n");
        }

        out.push_str(&format!(
            "fn generated_snapshot_{}(service: &DatabaseService) -> Array<Dictionary<Variant, Variant>> {{\n",
            table
        ));
        out.push_str("    let mut out = Array::<Dictionary<Variant, Variant>>::new();\n");
        out.push_str("    let Some(ctx) = service.ctx.as_ref() else {\n");
        out.push_str("        return out;\n");
        out.push_str("    };\n");
        out.push_str(&format!("    for row in ctx.db().{}().iter() {{\n", table));
        if table == "player_presence" {
            out.push_str("        let payload = serialize_player_presence(ctx, &row);\n");
            out.push_str("        out.push(&payload_to_dictionary(&payload));\n");
        } else {
            out.push_str(&format!(
                "        out.push(&payload_to_dictionary(&generated_payload_{}(&row)));\n",
                table
            ));
        }
        out.push_str("    }\n");
        out.push_str("    out\n");
        out.push_str("}\n\n");

        let keys = unique_keys.get(table).cloned().unwrap_or_default();
        if keys.is_empty() {
            out.push_str(&format!(
                "fn generated_query_{}(service: &DatabaseService, key: &str, value: &Variant) -> Array<Dictionary<Variant, Variant>> {{\n",
                table
            ));
            out.push_str("    let _ = (service, key, value);\n");
            out.push_str("    Array::<Dictionary<Variant, Variant>>::new()\n");
            out.push_str("}\n\n");
            continue;
        }

        out.push_str(&format!(
            "fn generated_query_{}(service: &DatabaseService, key: &str, value: &Variant) -> Array<Dictionary<Variant, Variant>> {{\n",
            table
        ));
        out.push_str("    let mut out = Array::<Dictionary<Variant, Variant>>::new();\n");
        out.push_str("    let Some(ctx) = service.ctx.as_ref() else {\n");
        out.push_str("        return out;\n");
        out.push_str("    };\n");
        out.push_str("    match key {\n");

        let field_types = table_field_types.get(table).cloned().unwrap_or_default();
        for key in keys {
            let field_ty = field_types.get(&key).map(|s| s.as_str()).unwrap_or("");
            out.push_str(&format!("        \"{}\" => {{\n", key));
            if field_ty == "String" {
                out.push_str("            if let Some(v) = variant_to_string(value) {\n");
                out.push_str(&format!(
                    "                if let Some(row) = ctx.db().{}().{}().find(&v) {{\n",
                    table, key
                ));
                if table == "player_presence" {
                    out.push_str(
                        "                    let payload = serialize_player_presence(ctx, &row);\n",
                    );
                    out.push_str(
                        "                    out.push(&payload_to_dictionary(&payload));\n",
                    );
                } else {
                    out.push_str(&format!("                    out.push(&payload_to_dictionary(&generated_payload_{}(&row)));\n", table));
                }
                out.push_str("                }\n");
                out.push_str("            }\n");
            } else if field_ty == "u64" {
                out.push_str("            if let Some(v) = variant_to_u64(value) {\n");
                out.push_str(&format!(
                    "                if let Some(row) = ctx.db().{}().{}().find(&v) {{\n",
                    table, key
                ));
                if table == "player_presence" {
                    out.push_str(
                        "                    let payload = serialize_player_presence(ctx, &row);\n",
                    );
                    out.push_str(
                        "                    out.push(&payload_to_dictionary(&payload));\n",
                    );
                } else {
                    out.push_str(&format!("                    out.push(&payload_to_dictionary(&generated_payload_{}(&row)));\n", table));
                }
                out.push_str("                }\n");
                out.push_str("            }\n");
            } else if field_ty == "u32" {
                out.push_str("            if let Some(v) = variant_to_u64(value) {\n");
                out.push_str(&format!(
                    "                if let Some(row) = ctx.db().{}().{}().find(&(v as u32)) {{\n",
                    table, key
                ));
                out.push_str(&format!("                    out.push(&payload_to_dictionary(&generated_payload_{}(&row)));\n", table));
                out.push_str("                }\n");
                out.push_str("            }\n");
            } else if field_ty.ends_with("Identity") {
                out.push_str("            if let Some(wanted) = variant_to_string(value) {\n");
                out.push_str("                let wanted = wanted.to_lowercase();\n");
                out.push_str(&format!(
                    "                for row in ctx.db().{}().iter() {{\n",
                    table
                ));
                out.push_str(&format!("                    if row.{}.to_hex().to_string().to_lowercase() == wanted {{\n", key));
                out.push_str(&format!("                        out.push(&payload_to_dictionary(&generated_payload_{}(&row)));\n", table));
                out.push_str("                        break;\n");
                out.push_str("                    }\n");
                out.push_str("                }\n");
                out.push_str("            }\n");
            } else {
                out.push_str("            let _ = value;\n");
            }
            out.push_str("            out\n");
            out.push_str("        },\n");
        }

        out.push_str("        _ => out,\n");
        out.push_str("    }\n");
        out.push_str("}\n\n");
    }

    out
}

fn parse_reducer_spec(module_bindings_dir: &PathBuf, reducer_name: &str) -> Option<ReducerSpec> {
    let file_path = module_bindings_dir.join(format!("{}_reducer.rs", reducer_name));
    let contents = fs::read_to_string(&file_path).ok()?;

    let mut in_args_struct = false;
    let mut args = Vec::new();

    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("pub(super) struct") && trimmed.ends_with("Args {") {
            in_args_struct = true;
            continue;
        }
        if in_args_struct && trimmed == "}" {
            break;
        }

        if in_args_struct && trimmed.starts_with("pub ") {
            let Some((name_part, ty_part)) = trimmed.trim_start_matches("pub ").split_once(':')
            else {
                continue;
            };
            let arg_name = name_part.trim().to_string();
            let rust_ty = ty_part.trim().trim_end_matches(',');
            let Some(kind) = map_reducer_arg_kind(rust_ty) else {
                println!(
                    "cargo:warning=Skipping reducer arg {}.{} with unsupported type `{}`",
                    reducer_name, arg_name, rust_ty
                );
                return None;
            };
            args.push(ReducerArg {
                name: arg_name,
                kind: kind.to_string(),
            });
        }
    }

    Some(ReducerSpec {
        name: reducer_name.to_string(),
        args,
    })
}

fn map_reducer_arg_kind(rust_ty: &str) -> Option<&'static str> {
    match rust_ty {
        "String" => Some("String"),
        "u64" => Some("U64"),
        "Vector3" => Some("Vec3"),
        "f32" | "f64" => Some("F64"),
        _ => None,
    }
}

fn render_reducer_registry(reducers: &[ReducerSpec]) -> String {
    let mut out = String::new();
    out.push_str("// AUTOGENERATED FILE. DO NOT EDIT.\n\n");
    out.push_str("stdb_define_reducers! {\n");
    out.push_str("    registry: REDUCER_REGISTRY,\n");
    out.push_str("    ctx: DbConnection,\n");
    out.push_str("    event: DbEvent,\n");
    out.push_str("    emit: emit_reducer_result,\n");
    out.push_str("    parse: stdb_parse_reducer_arg,\n");
    out.push_str("    convert: convert_reducer_arg,\n");
    out.push_str("    [\n");

    for reducer in reducers {
        out.push_str("        ");
        out.push_str(&reducer.name);
        out.push('(');
        for (index, arg) in reducer.args.iter().enumerate() {
            if index > 0 {
                out.push_str(", ");
            }
            out.push_str(&arg.name);
            out.push_str(": ");
            out.push_str(&arg.kind);
        }
        out.push_str("),\n");
    }

    out.push_str("    ]\n");
    out.push_str("}\n");
    out
}

fn render_godot_api(
    tables: &[String],
    reducers: &[String],
    unique_keys: &BTreeMap<String, Vec<String>>,
) -> String {
    let _ = (tables, reducers, unique_keys);
    String::new()
}

fn render_godot_api_impl(base_methods: &str, auto_methods: &str, custom_methods: &str) -> String {
    let mut out = String::new();
    out.push_str("// AUTOGENERATED FILE. DO NOT EDIT.\n\n");
    out.push_str("#[godot_api]\n");
    out.push_str("impl DatabaseService {\n");
    out.push_str(base_methods.trim());
    out.push_str("\n\n");
    out.push_str(auto_methods.trim());
    out.push_str("\n\n");
    out.push_str(custom_methods.trim());
    out.push_str("\n}\n");
    out
}

fn render_domains_gd(
    tables: &[String],
    unique_keys: &BTreeMap<String, Vec<String>>,
    reducer_specs: &[ReducerSpec],
) -> String {
    let mut out = String::new();
    out.push_str("# AUTOGENERATED FILE. DO NOT EDIT.\n");
    out.push_str("# Generated by rust/build.rs from SpacetimeDB bindings.\n\n");
    out.push_str("extends RefCounted\n\n");

    out.push_str("class TableDomain:\n");
    out.push_str("\textends RefCounted\n\n");
    out.push_str("\tvar _db\n");
    out.push_str("\tvar _table: String\n");
    out.push_str("\tvar _unique_keys: PackedStringArray\n\n");
    out.push_str("\tsignal added(row: Dictionary)\n");
    out.push_str("\tsignal updated(old_row: Dictionary, new_row: Dictionary)\n");
    out.push_str("\tsignal removed(row: Dictionary)\n");
    out.push_str(
        "\tsignal changed(event_name: String, old_row: Dictionary, new_row: Dictionary)\n\n",
    );
    out.push_str("\tfunc _init(db, table_name: String, unique_keys: PackedStringArray) -> void:\n");
    out.push_str("\t\t_db = db\n");
    out.push_str("\t\t_table = table_name\n");
    out.push_str("\t\t_unique_keys = unique_keys\n\n");
    out.push_str("\tfunc rows() -> Array:\n");
    out.push_str("\t\treturn _db.get_table_snapshot(_table)\n\n");
    out.push_str("\tfunc all() -> Array:\n");
    out.push_str("\t\treturn rows()\n\n");
    out.push_str("\tfunc where(key: String, value: Variant) -> Array:\n");
    out.push_str("\t\tvar result_rows: Array = _db.query_table(_table, key, value)\n");
    out.push_str("\t\treturn result_rows\n\n");
    out.push_str("\tfunc find(key: String, value: Variant) -> Dictionary:\n");
    out.push_str("\t\tif not _unique_keys.has(key):\n");
    out.push_str("\t\t\treturn {}\n");
    out.push_str("\t\tvar result_rows: Array = _db.query_table(_table, key, value)\n");
    out.push_str("\t\treturn result_rows[0] if not result_rows.is_empty() else {}\n\n\n");
    out.push_str("\tfunc _dispatch_row_event(event_name: String, old_row: Dictionary, new_row: Dictionary) -> void:\n");
    out.push_str("\t\temit_signal(\"changed\", event_name, old_row, new_row)\n");
    out.push_str("\t\tmatch event_name:\n");
    out.push_str("\t\t\t\"insert\":\n");
    out.push_str("\t\t\t\tif not new_row.is_empty():\n");
    out.push_str("\t\t\t\t\temit_signal(\"added\", new_row)\n");
    out.push_str("\t\t\t\"update\":\n");
    out.push_str("\t\t\t\temit_signal(\"updated\", old_row, new_row)\n");
    out.push_str("\t\t\t\"delete\":\n");
    out.push_str("\t\t\t\tif not old_row.is_empty():\n");
    out.push_str("\t\t\t\t\temit_signal(\"removed\", old_row)\n");
    out.push_str("\t\t\t_:\n");
    out.push_str("\t\t\t\tpass\n\n\n");

    out.push_str("class TablesDomain:\n");
    out.push_str("\textends RefCounted\n\n");
    for table in tables {
        out.push_str(&format!("\tvar {}: TableDomain\n", table));
    }
    out.push_str("\n\tfunc _init(db) -> void:\n");
    for table in tables {
        let keys = unique_keys.get(table).cloned().unwrap_or_default();
        let key_list = keys
            .iter()
            .map(|k| format!("\"{}\"", k))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!(
            "\t\t{} = TableDomain.new(db, \"{}\", PackedStringArray([{}]))\n",
            table, table, key_list
        ));
    }
    out.push_str("\n\n");
    out.push_str("\tfunc _dispatch_row_event(table_name: String, event_name: String, old_row: Dictionary, new_row: Dictionary) -> void:\n");
    out.push_str("\t\tmatch table_name:\n");
    for table in tables {
        out.push_str(&format!(
            "\t\t\t\"{}\":\n\t\t\t\t{}._dispatch_row_event(event_name, old_row, new_row)\n",
            table, table
        ));
    }
    out.push_str("\t\t\t_:\n\t\t\t\tpass\n\n\n");

    out.push_str("class ReducersDomain:\n");
    out.push_str("\textends RefCounted\n\n");
    out.push_str("\tsignal reducer_result(reducer_name: String, success: bool, error: String)\n");
    for reducer in reducer_specs {
        out.push_str(&format!(
            "\tsignal {}_result(success: bool, error: String)\n",
            reducer.name
        ));
    }
    out.push_str("\n");
    out.push_str("\tvar _db\n\n");
    out.push_str("\tfunc _init(db) -> void:\n");
    out.push_str("\t\t_db = db\n\n");
    for reducer in reducer_specs {
        let args_sig = reducer
            .args
            .iter()
            .map(|arg| {
                let ty = match arg.kind.as_str() {
                    "String" => "String",
                    "U64" => "int",
                    "Vec3" => "Vector3",
                    "F64" => "float",
                    _ => "Variant",
                };
                format!("{}: {}", arg.name, ty)
            })
            .collect::<Vec<_>>()
            .join(", ");
        let args_vec = reducer
            .args
            .iter()
            .map(|arg| arg.name.clone())
            .collect::<Vec<_>>()
            .join(", ");

        out.push_str(&format!("\tfunc {}({}) -> bool:\n", reducer.name, args_sig));
        out.push_str(&format!(
            "\t\treturn _db.call_reducer(\"{}\", [{}])\n\n",
            reducer.name, args_vec
        ));
    }

    out.push_str(
        "\tfunc _dispatch_result(reducer_name: String, success: bool, error: String) -> void:\n",
    );
    out.push_str("\t\temit_signal(\"reducer_result\", reducer_name, success, error)\n");
    out.push_str("\t\tmatch reducer_name:\n");
    for reducer in reducer_specs {
        out.push_str(&format!(
            "\t\t\t\"{}\":\n\t\t\t\temit_signal(\"{}_result\", success, error)\n",
            reducer.name, reducer.name
        ));
    }
    out.push_str("\t\t\t_:\n\t\t\t\tpass\n");

    out
}
