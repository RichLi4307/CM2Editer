//! v3 单一声明式官方 API 目录（`ApiCatalog`）
//!
//! 以 `docs/documentation.html`（及纠偏后 `docs/kb/` 与 `docs/code_api_reference.md`）为唯一权威，
//! 收录全部官方全局变量、通用/游戏/图形/音频/数学/向量/字符串/文件函数，以及 `Common` 与 18 类官方对象。

mod game;
mod global;
mod objects;
pub mod types;

pub use types::{
    ApiCatalog, ApiDefaultValue, ApiEntry, ApiEntryKind, ApiParamSpec, ApiParamType, ApiPortSpec,
    ArgStyle,
};

use std::sync::OnceLock;

static GLOBAL_CATALOG: OnceLock<ApiCatalog> = OnceLock::new();

impl ApiCatalog {
    /// 构建包含全部官方 API 条目的声明式目录
    pub fn build() -> Self {
        let mut entries = Vec::new();
        entries.extend(global::entries());
        entries.extend(game::entries());
        entries.extend(objects::entries());
        Self::from_entries(entries)
    }

    /// 返回全局共享的只读 `ApiCatalog` 单例
    pub fn global() -> &'static Self {
        GLOBAL_CATALOG.get_or_init(Self::build)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::enums::ADULT_TOYS;
    use std::collections::HashSet;

    #[test]
    fn test_catalog_unique_ids_and_non_empty_metadata() {
        let catalog = ApiCatalog::global();
        assert!(catalog.len() > 150, "expected full official catalog");

        let mut seen = HashSet::new();
        for entry in catalog.entries() {
            assert!(!entry.id.is_empty(), "entry id must not be empty");
            assert!(
                seen.insert(entry.id.clone()),
                "duplicate catalog entry id: {}",
                entry.id
            );
            assert!(
                !entry.code_name.is_empty(),
                "entry {} code_name must not be empty",
                entry.id
            );
            assert!(
                !entry.scene_category.is_empty(),
                "entry {} scene_category must not be empty",
                entry.id
            );
            assert!(
                !entry.description.is_empty(),
                "entry {} description must not be empty",
                entry.id
            );
            assert_eq!(catalog.get(&entry.id), Some(entry));
        }
    }

    #[test]
    fn test_no_destroy_or_fabricated_apis() {
        let catalog = ApiCatalog::global();

        for entry in catalog.entries() {
            assert_ne!(
                entry.code_name, "Destroy",
                "official .code has no .Destroy() method: {}",
                entry.id
            );
            assert!(
                !matches!(
                    entry.code_name.as_str(),
                    "Wait"
                        | "WaitForEvent"
                        | "WaitForThread"
                        | "WaitForFinish"
                        | "Foreach"
                        | "CreateImage"
                        | "CreateInteractObject"
                        | "CreateTriggerArea"
                        | "GetKeys"
                        | "GetValues"
                        | "Enqueue"
                        | "Dequeue"
                ),
                "fabricated or community-only symbol leaked into official catalog: {}",
                entry.code_name
            );
        }

        // List 官方仅有 6 个方法 + Common.FunctionExists，无 Clear/GetKeys
        let list_methods: Vec<&str> = catalog
            .methods_for_object("List")
            .into_iter()
            .map(|e| e.code_name.as_str())
            .collect();
        assert!(!list_methods.contains(&"Clear"));
        assert!(list_methods.contains(&"Insert"));
        assert!(list_methods.contains(&"Remove"));
        assert!(list_methods.contains(&"Count"));
        assert!(list_methods.contains(&"Contains"));
        assert!(list_methods.contains(&"IndexOf"));
        assert!(list_methods.contains(&"Keys"));
        assert!(list_methods.contains(&"FunctionExists"));
    }

    #[test]
    fn test_all_nine_global_states_and_types() {
        let catalog = ApiCatalog::global();
        let globals = catalog.global_states();
        assert_eq!(globals.len(), 9);

        let expected = [
            ("_state", ApiParamType::List),
            ("_stagechanged", ApiParamType::Boolean),
            ("_timediff", ApiParamType::Number),
            ("_time", ApiParamType::Number),
            ("_save", ApiParamType::List),
            ("_settings", ApiParamType::List),
            ("_mod", ApiParamType::List),
            ("_mods", ApiParamType::List),
            ("_name", ApiParamType::String),
        ];

        for (code_name, ty) in expected {
            let matches = catalog.by_code_name(code_name);
            assert_eq!(matches.len(), 1, "missing global state {code_name}");
            assert_eq!(matches[0].outputs.len(), 1);
            assert_eq!(matches[0].outputs[0].port_type, ty);
            assert!(!matches[0].is_flow);
        }
    }

    #[test]
    fn test_all_constructors_declare_output_object_type() {
        let catalog = ApiCatalog::global();
        let constructors = catalog.constructors();
        assert!(constructors.len() >= 25);
        for entry in constructors {
            assert_eq!(
                entry.outputs.len(),
                1,
                "constructor {} should have 1 output",
                entry.id
            );
            assert!(
                entry.outputs[0].object_type.is_some(),
                "constructor {} must declare object_type",
                entry.id
            );
        }
    }

    #[test]
    fn test_official_signature_corrections() {
        let catalog = ApiCatalog::global();

        // 1. GetMods & GetImageReference
        let Some(get_mods) = catalog.get("get_mods") else {
            panic!("missing get_mods");
        };
        assert_eq!(get_mods.outputs[0].port_type, ApiParamType::List);

        let Some(get_img) = catalog.get("get_image_reference") else {
            panic!("missing get_image_reference");
        };
        assert_eq!(get_img.outputs[0].port_type, ApiParamType::String);

        // 2. CreateMessengerChat 小写参数 + Title 位置参数
        let Some(chat_text) = catalog.get("create_messenger_chat_text") else {
            panic!("missing create_messenger_chat_text");
        };
        assert_eq!(chat_text.params[0].arg_style, ArgStyle::Positional);
        assert_eq!(
            chat_text.params[1].arg_style,
            ArgStyle::Named("icontext".to_string())
        );
        assert_eq!(
            chat_text.params[2].arg_style,
            ArgStyle::Named("icontextcolor".to_string())
        );
        assert_eq!(
            chat_text.params[3].arg_style,
            ArgStyle::Named("iconcolor".to_string())
        );
        let Some(chat_icon) = catalog.get("create_messenger_chat_icon") else {
            panic!("missing create_messenger_chat_icon");
        };
        assert_eq!(
            chat_icon.params[1].arg_style,
            ArgStyle::Named("iconfilename".to_string())
        );

        // 3. DropItem / PlaySoundEffect / CreateInteractArea 使用 x/y/z
        let Some(drop_item) = catalog.get("drop_item") else {
            panic!("missing drop_item");
        };
        assert!(
            drop_item
                .params
                .iter()
                .any(|p| p.arg_style == ArgStyle::Named("x".to_string()))
        );
        assert!(
            drop_item
                .params
                .iter()
                .any(|p| p.arg_style == ArgStyle::Named("y".to_string()))
        );
        assert!(
            drop_item
                .params
                .iter()
                .any(|p| p.arg_style == ArgStyle::Named("z".to_string()))
        );

        let Some(sfx) = catalog.get("play_sound_effect") else {
            panic!("missing play_sound_effect");
        };
        assert_eq!(sfx.params[0].arg_style, ArgStyle::Positional);
        assert!(
            sfx.params
                .iter()
                .any(|p| p.arg_style == ArgStyle::Named("x".to_string()))
        );

        let Some(interact) = catalog.get("create_interact_area") else {
            panic!("missing create_interact_area");
        };
        assert!(
            interact
                .params
                .iter()
                .any(|p| p.arg_style == ArgStyle::Named("r".to_string()))
        );

        // 4. List.Insert / List.Remove 命名参数 index / count
        let Some(list_insert) = catalog.get("list_insert") else {
            panic!("missing list_insert");
        };
        assert_eq!(
            list_insert.params[0].arg_style,
            ArgStyle::Named("index".to_string())
        );
        assert_eq!(
            list_insert.params[1].arg_style,
            ArgStyle::VariadicPositional
        );

        let Some(list_remove) = catalog.get("list_remove") else {
            panic!("missing list_remove");
        };
        assert_eq!(
            list_remove.params[0].arg_style,
            ArgStyle::Named("index".to_string())
        );
        assert_eq!(
            list_remove.params[1].arg_style,
            ArgStyle::Named("count".to_string())
        );

        // 5. CreateEventListener* 描述包含 _eventdata 与 _eventname
        let Some(evt_listener) = catalog.get("create_event_listener") else {
            panic!("missing create_event_listener");
        };
        assert!(evt_listener.description.contains("_eventdata"));
        assert!(evt_listener.description.contains("_eventname"));

        // 6. CreateArea 3 形态共享 code_name
        assert_eq!(catalog.by_code_name("CreateArea").len(), 3);

        // 7. B 类函数位置参数
        for id in [
            "add_current_rp",
            "format",
            "set_action",
            "create_condition",
            "create_thread",
            "create_listener",
            "stop_audio",
        ] {
            let Some(entry) = catalog.get(id) else {
                panic!("missing {id}");
            };
            assert_eq!(
                entry.params[0].arg_style,
                ArgStyle::Positional,
                "{id} first arg must be positional"
            );
        }

        // 8. NPC 读写属性方法使用单个可选位置参数
        for id in ["npc_stopped", "npc_strangeness", "npc_speed", "npc_glasses"] {
            let Some(entry) = catalog.get(id) else {
                panic!("missing {id}");
            };
            assert_eq!(entry.params.len(), 1);
            assert_eq!(entry.params[0].arg_style, ArgStyle::Positional);
            assert!(!entry.params[0].required);
        }

        // 9. AdultToy 11 项含 PistonFuta
        assert_eq!(ADULT_TOYS.len(), 11);
        assert!(ADULT_TOYS.contains(&"PistonFuta"));

        // 10. 新增重载、并发位置参数、Position List 一致性与官方默认值
        for id in [
            "call_function_ref",
            "call_method_ref",
            "create_zone_list",
            "equip_cosplay_list",
            "unequip_cosplay_list",
            "own_cosplay_list",
            "equip_adult_toy_list",
            "unequip_adult_toy_list",
        ] {
            assert!(catalog.get(id).is_some(), "missing overload {id}");
        }

        for id in [
            "create_thread",
            "thread_goto",
            "create_listener",
            "create_listener_local",
            "create_event_listener",
            "create_event_listener_local",
        ] {
            let Some(entry) = catalog.get(id) else {
                panic!("missing {id}");
            };
            let var_idx = entry
                .params
                .iter()
                .position(|p| p.arg_style == ArgStyle::VariadicPositional);
            let map_idx = entry
                .params
                .iter()
                .position(|p| p.arg_style == ArgStyle::ExpandedNamedMap);
            assert!(var_idx.is_some(), "{id} must allow variadic positional args");
            assert!(map_idx.is_some(), "{id} must allow expanded named map");
            assert!(var_idx < map_idx, "{id} variadic must precede expanded map");
        }

        for id in [
            "create_area_sphere",
            "create_area_cylinder",
            "create_area_cuboid",
        ] {
            let Some(entry) = catalog.get(id) else {
                panic!("missing {id}");
            };
            let Some(compass) = entry.params.iter().find(|p| p.name == "compass") else {
                panic!("{id} missing compass param");
            };
            assert_eq!(compass.default, Some(ApiDefaultValue::Bool(true)));
            assert!(compass.omit_if_default);
        }

        let Some(snaps) = catalog.get("get_all_snapshots") else {
            panic!("missing get_all_snapshots");
        };
        for p_name in ["deleted", "hidden"] {
            let Some(param) = snaps.params.iter().find(|p| p.name == p_name) else {
                panic!("get_all_snapshots missing {p_name}");
            };
            assert_eq!(param.default, Some(ApiDefaultValue::Bool(false)));
            assert!(param.omit_if_default);
        }

        for id in ["get_random_position", "npc_get_position"] {
            let Some(entry) = catalog.get(id) else {
                panic!("missing {id}");
            };
            assert_eq!(entry.outputs[0].port_type, ApiParamType::List);
            assert_eq!(entry.outputs[0].object_type.as_deref(), Some("List"));
        }
    }

    #[test]
    fn test_all_enum_ids_resolve_in_enums_registry() {
        use crate::api::enums::enum_values;

        let catalog = ApiCatalog::global();
        for entry in catalog.entries() {
            for param in &entry.params {
                if param.param_type == ApiParamType::Enum {
                    assert!(
                        param.enum_id.is_some(),
                        "{}.{} with Enum type must specify enum_id",
                        entry.id,
                        param.name
                    );
                }
                if let Some(enum_id) = &param.enum_id {
                    let Some(values) = enum_values(enum_id) else {
                        panic!(
                            "{}.{} references unknown enum_id `{}`",
                            entry.id, param.name, enum_id
                        );
                    };
                    assert!(
                        !values.is_empty(),
                        "enum_id `{enum_id}` must not be empty"
                    );
                }
            }
        }
    }

    #[test]
    fn test_list_outputs_and_object_types_closed_loop() {
        let catalog = ApiCatalog::global();
        let known_objects: HashSet<&str> = [
            "Common",
            "List",
            "Thread",
            "Listener",
            "EventListener",
            "MissionPanel",
            "MissionMenuItem",
            "Area",
            "Zone",
            "Condition",
            "ItemCondition",
            "InteractArea",
            "Text",
            "MessengerChat",
            "Audio",
            "Gallery",
            "Snapshot",
            "NPC",
            "Input",
        ]
        .into_iter()
        .collect();

        for entry in catalog.entries() {
            if let ApiEntryKind::Method(obj) = &entry.entry_kind {
                assert!(
                    known_objects.contains(obj.as_str()),
                    "unknown method object_type `{obj}` on {}",
                    entry.id
                );
            }
            for param in &entry.params {
                if let Some(obj) = &param.object_type {
                    assert!(
                        known_objects.contains(obj.as_str()),
                        "unknown param object_type `{obj}` on {}.{}",
                        entry.id,
                        param.name
                    );
                }
            }
            for port in &entry.outputs {
                if port.port_type == ApiParamType::List {
                    assert_eq!(
                        port.object_type.as_deref(),
                        Some("List"),
                        "List output {}.{} must tag object_type = \"List\"",
                        entry.id,
                        port.id
                    );
                }
                if let Some(obj) = &port.object_type {
                    assert!(
                        known_objects.contains(obj.as_str()),
                        "unknown output object_type `{obj}` on {}.{}",
                        entry.id,
                        port.id
                    );
                }
            }
        }
    }

    #[test]
    fn test_param_invariants_across_catalog() {
        let catalog = ApiCatalog::global();
        for entry in catalog.entries() {
            let mut param_names = HashSet::new();
            let mut named_keys = HashSet::new();
            let mut variadic_count = 0usize;
            let mut expanded_count = 0usize;

            for param in &entry.params {
                assert!(
                    param_names.insert(param.name.as_str()),
                    "duplicate param name `{}` in {}",
                    param.name,
                    entry.id
                );
                match &param.arg_style {
                    ArgStyle::Named(key) => {
                        assert!(
                            named_keys.insert(key.as_str()),
                            "duplicate named arg key `{}` in {}",
                            key,
                            entry.id
                        );
                    }
                    ArgStyle::VariadicPositional => {
                        variadic_count += 1;
                    }
                    ArgStyle::ExpandedNamedMap => {
                        expanded_count += 1;
                    }
                    ArgStyle::Positional => {}
                }
                assert!(
                    !(param.required && param.omit_if_default),
                    "param {}.{} cannot be both required and omit_if_default",
                    entry.id,
                    param.name
                );
                if param.arg_style != ArgStyle::ExpandedNamedMap && param.omit_if_default {
                    assert!(
                        param.default.is_some(),
                        "param {}.{} with omit_if_default must declare default",
                        entry.id,
                        param.name
                    );
                }
            }

            assert!(
                variadic_count <= 1,
                "{} has multiple VariadicPositional params",
                entry.id
            );
            assert!(
                expanded_count <= 1,
                "{} has multiple ExpandedNamedMap params",
                entry.id
            );
        }
    }

    #[test]
    fn test_methods_for_object_includes_common() {
        let catalog = ApiCatalog::global();
        for obj_type in [
            "List",
            "Thread",
            "Listener",
            "EventListener",
            "MissionPanel",
            "MissionMenuItem",
            "Area",
            "Zone",
            "Condition",
            "ItemCondition",
            "InteractArea",
            "Text",
            "MessengerChat",
            "Audio",
            "Gallery",
            "Snapshot",
            "NPC",
            "Input",
        ] {
            let methods = catalog.methods_for_object(obj_type);
            assert!(
                methods.iter().any(|m| m.id == "common_function_exists"),
                "{obj_type} must inherit Common.FunctionExists"
            );
        }

        let npc_methods = catalog.methods_for_object("NPC");
        // 26 个官方 NPC 方法（AddWaypoint 拆为 2 形态 => 27 条）+ 1 个 Common = 28
        assert_eq!(npc_methods.len(), 28);
    }

    #[test]
    fn test_catalog_and_default_value_json_roundtrip() {
        let defaults = vec![
            ApiDefaultValue::Null,
            ApiDefaultValue::Bool(true),
            ApiDefaultValue::Number(1.5),
            ApiDefaultValue::String("Residence".to_string()),
            ApiDefaultValue::Vec3([1.0, 2.0, 3.0]),
            ApiDefaultValue::Quat([0.0, 0.0, 0.0, 1.0]),
            ApiDefaultValue::Color([0.5, 1.0, 1.0, 1.0]),
        ];
        let Ok(defaults_json) = serde_json::to_string(&defaults) else {
            panic!("failed to serialize ApiDefaultValue list");
        };
        let Ok(decoded_defaults) = serde_json::from_str::<Vec<ApiDefaultValue>>(&defaults_json)
        else {
            panic!("failed to deserialize ApiDefaultValue list");
        };
        assert_eq!(defaults, decoded_defaults);

        let catalog = ApiCatalog::global();
        let Ok(json) = serde_json::to_string(catalog) else {
            panic!("failed to serialize ApiCatalog");
        };
        let Ok(decoded) = serde_json::from_str::<ApiCatalog>(&json) else {
            panic!("failed to deserialize ApiCatalog");
        };
        assert_eq!(catalog, &decoded);
        assert!(decoded.get("thread_goto").is_some());
        assert!(decoded.get("create_area_sphere").is_some());
    }
}
