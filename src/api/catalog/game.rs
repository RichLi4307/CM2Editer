//! 官方游戏玩法函数、补充游戏函数、图形设置与全局音频函数声明

use super::types::{
    ApiDefaultValue, ApiEntry, ApiEntryKind, ApiParamSpec, ApiParamType, ApiPortSpec,
};

/// 返回全部游戏函数、图形与全局音频 API 条目
pub(crate) fn entries() -> Vec<ApiEntry> {
    let mut list = Vec::new();
    list.extend(game_functions());
    list.extend(additional_game_functions());
    list.extend(graphics_and_audio_functions());
    list
}

fn game_functions() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "get_language".to_string(),
            code_name: "GetLanguage".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.general".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::new(
                "out_language",
                ApiParamType::String,
                "语言代码：En / Ja / Ko / Sc / Tc",
            )],
            is_flow: false,
            description: "获取当前游戏界面语言代码（En / Ja / Ko / Sc / Tc）".to_string(),
        },
        ApiEntry {
            id: "translate".to_string(),
            code_name: "Translate".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.general".to_string(),
            params: vec![
                ApiParamSpec::pos("key", ApiParamType::String, true, "游戏内置本地化键"),
                ApiParamSpec::variadic(
                    "params",
                    ApiParamType::String,
                    "可选格式化参数（变长位置参数）",
                ),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_text",
                ApiParamType::String,
                "本地化后的字符串",
            )],
            is_flow: false,
            description: "通过游戏 Localizer 翻译预定义本地化键".to_string(),
        },
        ApiEntry {
            id: "drop_item".to_string(),
            code_name: "DropItem".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.items".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "itemtype",
                    "itemtype",
                    ApiParamType::Enum,
                    true,
                    "掉落物类型（itemtype=）",
                )
                .with_enum("drop_item_types"),
                ApiParamSpec::named(
                    "stage",
                    "stage",
                    ApiParamType::Enum,
                    true,
                    "目标场景名（stage=）",
                )
                .with_enum("stage_types"),
                ApiParamSpec::named("x", "x", ApiParamType::Number, true, "X 坐标（x=）"),
                ApiParamSpec::named("y", "y", ApiParamType::Number, true, "Y 坐标（y=）"),
                ApiParamSpec::named("z", "z", ApiParamType::Number, true, "Z 坐标（z=）"),
                ApiParamSpec::named(
                    "rx",
                    "rx",
                    ApiParamType::Number,
                    false,
                    "可选旋转四元数 RX（rx=）",
                ),
                ApiParamSpec::named(
                    "ry",
                    "ry",
                    ApiParamType::Number,
                    false,
                    "可选旋转四元数 RY（ry=）",
                ),
                ApiParamSpec::named(
                    "rz",
                    "rz",
                    ApiParamType::Number,
                    false,
                    "可选旋转四元数 RZ（rz=）",
                ),
                ApiParamSpec::named(
                    "rw",
                    "rw",
                    ApiParamType::Number,
                    false,
                    "可选旋转四元数 RW（rw=）",
                ),
                ApiParamSpec::named(
                    "compass",
                    "compass",
                    ApiParamType::Boolean,
                    false,
                    "是否在罗盘显示图标（compass=）",
                )
                .with_default(ApiDefaultValue::Bool(true))
                .omit_if_default(),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_item",
                ApiParamType::Any,
                "掉落物标识（String/Number），失败返回 null",
            )],
            is_flow: true,
            description: "在指定场景坐标放置掉落物（坐标命名参数形式）".to_string(),
        },
        ApiEntry {
            id: "drop_item_pos".to_string(),
            code_name: "DropItem".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.items".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "itemtype",
                    "itemtype",
                    ApiParamType::Enum,
                    true,
                    "掉落物类型（itemtype=）",
                )
                .with_enum("drop_item_types"),
                ApiParamSpec::named(
                    "position",
                    "position",
                    ApiParamType::List,
                    true,
                    "含 stage/x/y/z（及可选 rx/ry/rz/rw）的位置 List（position=）",
                ),
                ApiParamSpec::named(
                    "compass",
                    "compass",
                    ApiParamType::Boolean,
                    false,
                    "是否在罗盘显示图标（compass=）",
                )
                .with_default(ApiDefaultValue::Bool(true))
                .omit_if_default(),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_item",
                ApiParamType::Any,
                "掉落物标识（String/Number），失败返回 null",
            )],
            is_flow: true,
            description: "在指定 Position 列表坐标处放置掉落物".to_string(),
        },
        ApiEntry {
            id: "collect_item".to_string(),
            code_name: "CollectItem".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.items".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "itemtype",
                    "itemtype",
                    ApiParamType::Enum,
                    true,
                    "掉落物类型（itemtype=）",
                )
                .with_enum("drop_item_types"),
                ApiParamSpec::named(
                    "stage",
                    "stage",
                    ApiParamType::Enum,
                    false,
                    "可选场景名（stage=）",
                )
                .with_enum("stage_types"),
                ApiParamSpec::named("x", "x", ApiParamType::Number, false, "可选 X 坐标（x=）"),
                ApiParamSpec::named("y", "y", ApiParamType::Number, false, "可选 Y 坐标（y=）"),
                ApiParamSpec::named("z", "z", ApiParamType::Number, false, "可选 Z 坐标（z=）"),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_collected",
                ApiParamType::Boolean,
                "是否成功回收物品",
            )],
            is_flow: true,
            description: "从场景中回收指定类型（及可选坐标）的掉落物".to_string(),
        },
        ApiEntry {
            id: "collect_item_pos".to_string(),
            code_name: "CollectItem".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.items".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "itemtype",
                    "itemtype",
                    ApiParamType::Enum,
                    true,
                    "掉落物类型（itemtype=）",
                )
                .with_enum("drop_item_types"),
                ApiParamSpec::named(
                    "position",
                    "position",
                    ApiParamType::List,
                    true,
                    "含 stage/x/y/z 的位置 List（position=）",
                ),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_collected",
                ApiParamType::Boolean,
                "是否成功回收物品",
            )],
            is_flow: true,
            description: "按 Position 列表回收指定位置的掉落物".to_string(),
        },
        ApiEntry {
            id: "collect_item_id".to_string(),
            code_name: "CollectItem".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.items".to_string(),
            params: vec![ApiParamSpec::named(
                "itemtype",
                "itemtype",
                ApiParamType::Number,
                true,
                "DropItem 返回的数字实例 ID（itemtype=）",
            )],
            outputs: vec![ApiPortSpec::new(
                "out_collected",
                ApiParamType::Boolean,
                "是否成功回收物品",
            )],
            is_flow: true,
            description: "按 DropItem 返回的数字实例 ID 回收多实例掉落物（如地面/墙面假阳具）"
                .to_string(),
        },
        ApiEntry {
            id: "set_vibrator".to_string(),
            code_name: "SetVibrator".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.equipment".to_string(),
            params: vec![ApiParamSpec::pos(
                "vibrator_strength",
                ApiParamType::Enum,
                true,
                "跳蛋强度：Off / Low / High / Random（或对应数值）",
            )
            .with_enum("vibrator_strengths")
            .with_default(ApiDefaultValue::String("Off".to_string()))],
            outputs: vec![],
            is_flow: true,
            description: "设置跳蛋强度（位置参数）".to_string(),
        },
        ApiEntry {
            id: "set_piston".to_string(),
            code_name: "SetPiston".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.equipment".to_string(),
            params: vec![ApiParamSpec::pos(
                "piston_strength",
                ApiParamType::Enum,
                true,
                "活塞机强度：Off / Low / Medium / High / Random（或对应数值）",
            )
            .with_enum("piston_strengths")
            .with_default(ApiDefaultValue::String("Off".to_string()))],
            outputs: vec![],
            is_flow: true,
            description: "设置活塞机强度（位置参数）".to_string(),
        },
        ApiEntry {
            id: "lock_handcuffs".to_string(),
            code_name: "LockHandcuffs".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.equipment".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "handcuffstype",
                    "handcuffstype",
                    ApiParamType::Enum,
                    true,
                    "手铐类型（handcuffstype=）",
                )
                .with_enum("handcuffs_types")
                .with_default(ApiDefaultValue::String("Handcuff".to_string())),
                ApiParamSpec::named(
                    "attachtoobject",
                    "attachtoobject",
                    ApiParamType::Boolean,
                    false,
                    "是否铐在身后/固定物体上（attachtoobject=）",
                )
                .with_default(ApiDefaultValue::Bool(false))
                .omit_if_default(),
                ApiParamSpec::named(
                    "duration",
                    "duration",
                    ApiParamType::Number,
                    false,
                    "定时手铐时长（秒，duration=）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "给玩家锁上指定类型的手铐".to_string(),
        },
        ApiEntry {
            id: "unlock_handcuffs".to_string(),
            code_name: "UnlockHandcuffs".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.equipment".to_string(),
            params: vec![],
            outputs: vec![],
            is_flow: true,
            description: "解开玩家当前佩戴的手铐".to_string(),
        },
        ApiEntry {
            id: "equip_cosplay".to_string(),
            code_name: "EquipCosplay".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.equipment".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "cosplay_key",
                    ApiParamType::Namespace,
                    true,
                    "服装键名或服装键名 List（位置参数）",
                ),
                ApiParamSpec::variadic(
                    "more_cosplays",
                    ApiParamType::Namespace,
                    "更多服装键名或 List（变长位置参数）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "穿戴一件或多件角色扮演服装（变长位置参数）".to_string(),
        },
        ApiEntry {
            id: "equip_cosplay_list".to_string(),
            code_name: "EquipCosplay".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.equipment".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "cosplay_keys",
                    ApiParamType::List,
                    true,
                    "服装键名列表（位置参数）",
                ),
                ApiParamSpec::variadic(
                    "more_lists",
                    ApiParamType::List,
                    "更多服装键名列表（变长位置参数）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "通过服装键名列表穿戴服装（List 重载）".to_string(),
        },
        ApiEntry {
            id: "unequip_cosplay".to_string(),
            code_name: "UnequipCosplay".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.equipment".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "cosplay_key",
                    ApiParamType::Namespace,
                    true,
                    "要脱下的服装键名或 List（位置参数）",
                ),
                ApiParamSpec::variadic(
                    "more_cosplays",
                    ApiParamType::Namespace,
                    "更多服装键名或 List（变长位置参数）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "脱下指定角色扮演服装（变长位置参数）".to_string(),
        },
        ApiEntry {
            id: "unequip_cosplay_list".to_string(),
            code_name: "UnequipCosplay".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.equipment".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "cosplay_keys",
                    ApiParamType::List,
                    true,
                    "要脱下的服装键名列表（位置参数）",
                ),
                ApiParamSpec::variadic(
                    "more_lists",
                    ApiParamType::List,
                    "更多服装键名列表（变长位置参数）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "通过服装键名列表脱下指定服装（List 重载）".to_string(),
        },
        ApiEntry {
            id: "unequip_all_cosplay".to_string(),
            code_name: "UnequipAllCosplay".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.equipment".to_string(),
            params: vec![],
            outputs: vec![],
            is_flow: true,
            description: "脱下玩家当前穿着的所有角色扮演服装".to_string(),
        },
        ApiEntry {
            id: "own_cosplay".to_string(),
            code_name: "OwnCosplay".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.equipment".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "owns",
                    "owns",
                    ApiParamType::Boolean,
                    true,
                    "是否拥有（owns=）",
                )
                .with_default(ApiDefaultValue::Bool(true)),
                ApiParamSpec::pos(
                    "cosplay_key",
                    ApiParamType::Namespace,
                    true,
                    "服装键名或 List（位置参数）",
                ),
                ApiParamSpec::variadic(
                    "more_cosplays",
                    ApiParamType::Namespace,
                    "更多服装键名或 List（变长位置参数）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "设置玩家对指定服装的拥有状态（owns= 命名参数 + 变长位置参数）"
                .to_string(),
        },
        ApiEntry {
            id: "own_cosplay_list".to_string(),
            code_name: "OwnCosplay".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.equipment".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "owns",
                    "owns",
                    ApiParamType::Boolean,
                    true,
                    "是否拥有（owns=）",
                )
                .with_default(ApiDefaultValue::Bool(true)),
                ApiParamSpec::pos(
                    "cosplay_keys",
                    ApiParamType::List,
                    true,
                    "服装键名列表（位置参数）",
                ),
                ApiParamSpec::variadic(
                    "more_lists",
                    ApiParamType::List,
                    "更多服装键名列表（变长位置参数）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "通过服装键名列表设置玩家对服装的拥有状态（List 重载）".to_string(),
        },
        ApiEntry {
            id: "equip_adult_toy".to_string(),
            code_name: "EquipAdultToy".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.equipment".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "adult_toy",
                    ApiParamType::Enum,
                    true,
                    "成人玩具名称或 List（位置参数）",
                )
                .with_enum("adult_toys"),
                ApiParamSpec::variadic(
                    "more_toys",
                    ApiParamType::Enum,
                    "更多成人玩具名称或 List（变长位置参数）",
                )
                .with_enum("adult_toys"),
            ],
            outputs: vec![],
            is_flow: true,
            description: "装备一件或多件成人玩具（变长位置参数）".to_string(),
        },
        ApiEntry {
            id: "equip_adult_toy_list".to_string(),
            code_name: "EquipAdultToy".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.equipment".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "adult_toys",
                    ApiParamType::List,
                    true,
                    "成人玩具名称列表（位置参数）",
                ),
                ApiParamSpec::variadic(
                    "more_lists",
                    ApiParamType::List,
                    "更多成人玩具名称列表（变长位置参数）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "通过名称列表装备成人玩具（List 重载）".to_string(),
        },
        ApiEntry {
            id: "unequip_adult_toy".to_string(),
            code_name: "UnequipAdultToy".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.equipment".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "adult_toy",
                    ApiParamType::Enum,
                    true,
                    "要卸下的成人玩具名称或 List（位置参数）",
                )
                .with_enum("adult_toys"),
                ApiParamSpec::variadic(
                    "more_toys",
                    ApiParamType::Enum,
                    "更多成人玩具名称或 List（变长位置参数）",
                )
                .with_enum("adult_toys"),
            ],
            outputs: vec![],
            is_flow: true,
            description: "卸下指定成人玩具（变长位置参数）".to_string(),
        },
        ApiEntry {
            id: "unequip_adult_toy_list".to_string(),
            code_name: "UnequipAdultToy".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.equipment".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "adult_toys",
                    ApiParamType::List,
                    true,
                    "要卸下的成人玩具名称列表（位置参数）",
                ),
                ApiParamSpec::variadic(
                    "more_lists",
                    ApiParamType::List,
                    "更多成人玩具名称列表（变长位置参数）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "通过名称列表卸下指定成人玩具（List 重载）".to_string(),
        },
        ApiEntry {
            id: "set_player_position".to_string(),
            code_name: "SetPlayerPosition".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.player".to_string(),
            params: vec![
                ApiParamSpec::named("x", "x", ApiParamType::Number, false, "X 坐标（x=）"),
                ApiParamSpec::named("y", "y", ApiParamType::Number, false, "Y 坐标（y=）"),
                ApiParamSpec::named("z", "z", ApiParamType::Number, false, "Z 坐标（z=）"),
                ApiParamSpec::named("rx", "rx", ApiParamType::Number, false, "旋转 RX（rx=）"),
                ApiParamSpec::named("ry", "ry", ApiParamType::Number, false, "旋转 RY（ry=）"),
                ApiParamSpec::named("rz", "rz", ApiParamType::Number, false, "旋转 RZ（rz=）"),
                ApiParamSpec::named("rw", "rw", ApiParamType::Number, false, "旋转 RW（rw=）"),
            ],
            outputs: vec![],
            is_flow: true,
            description: "按分量命名参数设置玩家位置与朝向四元数".to_string(),
        },
        ApiEntry {
            id: "set_player_position_list".to_string(),
            code_name: "SetPlayerPosition".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.player".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "position",
                    "position",
                    ApiParamType::Vector,
                    false,
                    "位置 Vector/List（position=）",
                ),
                ApiParamSpec::named(
                    "rotation",
                    "rotation",
                    ApiParamType::Quaternion,
                    false,
                    "朝向 Quaternion/List（rotation=）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "按 position= 与 rotation= 列表设置玩家位置与朝向".to_string(),
        },
        ApiEntry {
            id: "set_stage".to_string(),
            code_name: "SetStage".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.player".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "stage_type",
                    ApiParamType::Enum,
                    false,
                    "目标场景名（位置参数；可省略仅改昼夜）",
                )
                .with_enum("stage_types"),
                ApiParamSpec::named(
                    "daytime",
                    "daytime",
                    ApiParamType::Boolean,
                    false,
                    "是否白天（daytime=）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "切换玩家所在场景及昼夜状态".to_string(),
        },
        ApiEntry {
            id: "set_camera".to_string(),
            code_name: "SetCamera".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.player".to_string(),
            params: vec![
                ApiParamSpec::named("pitch", "pitch", ApiParamType::Number, false, "俯仰角（度，pitch=）"),
                ApiParamSpec::named("yaw", "yaw", ApiParamType::Number, false, "偏航角（度，第一人称无效，yaw=）"),
                ApiParamSpec::named("lock", "lock", ApiParamType::Boolean, false, "是否锁定相机控制（lock=）"),
            ],
            outputs: vec![],
            is_flow: true,
            description: "设置相机角度与锁定状态".to_string(),
        },
        ApiEntry {
            id: "set_action".to_string(),
            code_name: "SetAction".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.player".to_string(),
            params: vec![ApiParamSpec::pos(
                "action",
                ApiParamType::Enum,
                true,
                "玩家动作名称（位置参数）",
            )
            .with_enum("actions")],
            outputs: vec![],
            is_flow: true,
            description: "设置玩家当前动作状态".to_string(),
        },
        ApiEntry {
            id: "set_futanari".to_string(),
            code_name: "SetFutanari".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.player".to_string(),
            params: vec![ApiParamSpec::pos(
                "futanari_active",
                ApiParamType::Boolean,
                true,
                "是否启用扶她状态（位置参数）",
            )],
            outputs: vec![],
            is_flow: true,
            description: "开关玩家扶她状态".to_string(),
        },
        ApiEntry {
            id: "set_skill".to_string(),
            code_name: "SetSkill".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.player".to_string(),
            params: vec![
                ApiParamSpec::pos("skill", ApiParamType::Enum, true, "技能名称（位置参数）")
                    .with_enum("skills"),
                ApiParamSpec::pos("enabled", ApiParamType::Boolean, true, "是否激活（位置参数）"),
            ],
            outputs: vec![],
            is_flow: true,
            description: "启用或关闭指定技能".to_string(),
        },
        ApiEntry {
            id: "set_player_data".to_string(),
            code_name: "SetPlayerData".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.player".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "data_name",
                    ApiParamType::String,
                    true,
                    "属性名或字典名（BodyPaintTypeDict / HairCustomizeDataDict）",
                ),
                ApiParamSpec::pos(
                    "data_value",
                    ApiParamType::Any,
                    true,
                    "属性值（或 BodyPaintType / HairType）",
                ),
                ApiParamSpec::variadic(
                    "extra_args",
                    ApiParamType::Any,
                    "3/4 参字典重载所需的额外位置参数（Active 或 DataName + DataValue）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "修改玩家外观或内部状态数据（支持 2/3/4 位置参数重载）".to_string(),
        },
        ApiEntry {
            id: "set_skill_shortcut".to_string(),
            code_name: "SetSkillShortcut".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.player".to_string(),
            params: vec![
                ApiParamSpec::pos("slot", ApiParamType::Number, true, "快捷槽索引 (0..7)"),
                ApiParamSpec::pos(
                    "action_index",
                    ApiParamType::Number,
                    true,
                    "动作索引 (0..30)",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "设置动作轮盘快捷槽绑定的动作索引".to_string(),
        },
        ApiEntry {
            id: "get_skill_shortcut".to_string(),
            code_name: "GetSkillShortcut".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.player".to_string(),
            params: vec![ApiParamSpec::pos(
                "slot",
                ApiParamType::Number,
                true,
                "快捷槽索引 (0..7)",
            )],
            outputs: vec![ApiPortSpec::new(
                "out_action_index",
                ApiParamType::Number,
                "槽位当前动作索引",
            )],
            is_flow: false,
            description: "读取动作轮盘指定快捷槽的动作索引".to_string(),
        },
        ApiEntry {
            id: "get_random_position".to_string(),
            code_name: "GetRandomPosition".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.stage".to_string(),
            params: vec![ApiParamSpec::pos(
                "min_range",
                ApiParamType::Number,
                true,
                "距玩家最小距离（位置参数）",
            )],
            outputs: vec![ApiPortSpec::typed_object(
                "out_position",
                ApiParamType::List,
                "List",
                "随机点位 List（含 stage/x/y/z），无有效点时为 null",
            )],
            is_flow: false,
            description: "从当前场景 StageRandomPositionManager 获取距玩家至少 minRange 的随机位置".to_string(),
        },
        stat_fn_1("add_current_earn_rp", "AddCurrentEarnRP", "rp_value", "增加本次外出已赚取 RP 并返回新值"),
        stat_fn_1("set_current_earn_rp", "SetCurrentEarnRP", "rp_value", "设置本次外出已赚取 RP 并返回新值"),
        stat_fn_0("get_current_earn_rp", "GetCurrentEarnRP", "获取本次外出已赚取 RP"),
        stat_fn_1("add_current_rp", "AddCurrentRP", "rp_value", "增加玩家当前持有总 RP 并返回新值"),
        stat_fn_1("set_current_rp", "SetCurrentRP", "rp_value", "设置玩家当前持有总 RP 并返回新值"),
        stat_fn_0("get_current_rp", "GetCurrentRP", "获取玩家当前持有总 RP"),
        stat_fn_1("set_ecstasy", "SetEcstasy", "value", "设置快感值并返回新值"),
        stat_fn_1("add_ecstasy", "AddEcstasy", "value", "增加快感值并返回新值"),
        stat_fn_0("get_ecstasy", "GetEcstasy", "获取当前快感值"),
        stat_fn_1("set_stamina", "SetStamina", "value", "设置体力值（上限见 _state.StaminaMax）并返回新值"),
        stat_fn_1("add_stamina", "AddStamina", "value", "增加体力值并返回新值"),
        stat_fn_0("get_stamina", "GetStamina", "获取当前体力值"),
        stat_fn_1("set_moisture", "SetMoisture", "value", "设置尿意值并返回新值"),
        stat_fn_1("add_moisture", "AddMoisture", "value", "增加尿意值并返回新值"),
        stat_fn_0("get_moisture", "GetMoisture", "获取当前尿意值"),
        ApiEntry {
            id: "set_item_count".to_string(),
            code_name: "SetItemCount".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.items".to_string(),
            params: vec![
                ApiParamSpec::pos("item", ApiParamType::Enum, true, "物品名称（位置参数）")
                    .with_enum("items"),
                ApiParamSpec::pos("new_count", ApiParamType::Number, true, "新数量（位置参数）"),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_count",
                ApiParamType::Number,
                "更新后的物品数量",
            )],
            is_flow: true,
            description: "设置玩家背包中指定物品的数量".to_string(),
        },
        ApiEntry {
            id: "add_item_count".to_string(),
            code_name: "AddItemCount".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.items".to_string(),
            params: vec![
                ApiParamSpec::pos("item", ApiParamType::Enum, true, "物品名称（位置参数）")
                    .with_enum("items"),
                ApiParamSpec::pos("add_count", ApiParamType::Number, true, "增量数量（位置参数）"),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_count",
                ApiParamType::Number,
                "更新后的物品数量",
            )],
            is_flow: true,
            description: "增减玩家背包中指定物品的数量".to_string(),
        },
        ApiEntry {
            id: "get_item_count".to_string(),
            code_name: "GetItemCount".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.items".to_string(),
            params: vec![
                ApiParamSpec::pos("item", ApiParamType::Enum, true, "物品名称（位置参数）")
                    .with_enum("items"),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_count",
                ApiParamType::Number,
                "当前物品数量",
            )],
            is_flow: false,
            description: "获取玩家背包中指定物品的数量".to_string(),
        },
        ApiEntry {
            id: "can_game_over".to_string(),
            code_name: "CanGameOver".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.general".to_string(),
            params: vec![ApiParamSpec::pos(
                "value",
                ApiParamType::Boolean,
                false,
                "可选新值；省略则仅读取",
            )],
            outputs: vec![ApiPortSpec::new(
                "out_value",
                ApiParamType::Boolean,
                "当前是否允许被发现时触发 GameOver",
            )],
            is_flow: true,
            description: "读取或设置被 NPC 发现时是否允许触发 GameOver".to_string(),
        },
        ApiEntry {
            id: "trigger_game_over".to_string(),
            code_name: "TriggerGameOver".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.general".to_string(),
            params: vec![],
            outputs: vec![],
            is_flow: true,
            description: "强制触发 GameOver（并将 _state.GameOver 置为 true）".to_string(),
        },
        ApiEntry {
            id: "play_sound_effect".to_string(),
            code_name: "PlaySoundEffect".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.audio".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "sound_effect_name",
                    ApiParamType::Enum,
                    true,
                    "内置音效名（位置参数）",
                )
                .with_enum("sound_effects"),
                ApiParamSpec::named(
                    "volume",
                    "volume",
                    ApiParamType::Number,
                    false,
                    "音量 (0..1，volume=)",
                )
                .with_default(ApiDefaultValue::Number(1.0))
                .omit_if_default(),
                ApiParamSpec::named("x", "x", ApiParamType::Number, false, "3D 坐标 X（x=）"),
                ApiParamSpec::named("y", "y", ApiParamType::Number, false, "3D 坐标 Y（y=）"),
                ApiParamSpec::named("z", "z", ApiParamType::Number, false, "3D 坐标 Z（z=）"),
            ],
            outputs: vec![],
            is_flow: true,
            description: "播放游戏内置音效（省略 x/y/z 时作为非 3D 音效播放）".to_string(),
        },
        ApiEntry {
            id: "set_stage_rank_limit".to_string(),
            code_name: "SetStageRankLimit".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.stage".to_string(),
            params: vec![
                ApiParamSpec::pos("stage_type", ApiParamType::Enum, true, "场景名称（位置参数）")
                    .with_enum("stage_types"),
                ApiParamSpec::pos(
                    "rank",
                    ApiParamType::Number,
                    true,
                    "等级限制（<0 恢复游戏默认）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "修改进入及快速传送至指定场景所需的等级限制".to_string(),
        },
        ApiEntry {
            id: "get_stage_rank_limit".to_string(),
            code_name: "GetStageRankLimit".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.stage".to_string(),
            params: vec![ApiParamSpec::pos(
                "stage_type",
                ApiParamType::Enum,
                true,
                "场景名称（位置参数）",
            )
            .with_enum("stage_types")],
            outputs: vec![ApiPortSpec::new(
                "out_rank",
                ApiParamType::Number,
                "场景当前等级限制",
            )],
            is_flow: false,
            description: "获取指定场景当前的等级限制".to_string(),
        },
        ApiEntry {
            id: "set_portal_enabled".to_string(),
            code_name: "SetPortalEnabled".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.stage".to_string(),
            params: vec![
                ApiParamSpec::pos("stage_type", ApiParamType::Enum, true, "目标场景（位置参数）")
                    .with_enum("stage_types"),
                ApiParamSpec::pos("enabled", ApiParamType::Boolean, true, "是否启用传送门"),
            ],
            outputs: vec![],
            is_flow: true,
            description: "启用或禁用通往指定场景的传送门（切图后重置）".to_string(),
        },
        ApiEntry {
            id: "get_all_waypoints".to_string(),
            code_name: "GetAllWaypoints".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.stage".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::typed_object(
                "out_waypoints",
                ApiParamType::List,
                "List",
                "当前场景路点列表（每项含 Type/RouteInteractType/Position）",
            )],
            is_flow: false,
            description: "获取当前场景中的所有 NPC 交互路点信息列表".to_string(),
        },
        ApiEntry {
            id: "set_sex_position".to_string(),
            code_name: "SetSexPosition".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.sex".to_string(),
            params: vec![ApiParamSpec::pos(
                "sex_position",
                ApiParamType::Enum,
                true,
                "体位名称：StandBack / Kijoui（位置参数）",
            )
            .with_enum("sex_positions")],
            outputs: vec![],
            is_flow: true,
            description: "设置当前互动体位".to_string(),
        },
        ApiEntry {
            id: "deactivate_sex".to_string(),
            code_name: "DeactivateSex".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.sex".to_string(),
            params: vec![],
            outputs: vec![],
            is_flow: true,
            description: "结束当前性爱互动状态".to_string(),
        },
        ApiEntry {
            id: "trigger_sex_orgasm".to_string(),
            code_name: "TriggerSexOrgasm".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.sex".to_string(),
            params: vec![],
            outputs: vec![],
            is_flow: true,
            description: "强制触发高潮（隐式将快感值置为 1）".to_string(),
        },
        ApiEntry {
            id: "set_sex_menu".to_string(),
            code_name: "SetSexMenu".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.sex".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "canfinish",
                    "canfinish",
                    ApiParamType::Boolean,
                    false,
                    "是否允许点击结束按钮（canfinish=）",
                ),
                ApiParamSpec::named(
                    "canposition",
                    "canposition",
                    ApiParamType::Any,
                    false,
                    "是否允许切换体位（Boolean 或 0 基 Boolean List，canposition=）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "控制互动菜单的结束按钮与体位切换按钮可用性".to_string(),
        },
    ]
}

fn stat_fn_1(id: &str, code_name: &str, arg_name: &str, desc: &str) -> ApiEntry {
    ApiEntry {
        id: id.to_string(),
        code_name: code_name.to_string(),
        entry_kind: ApiEntryKind::GameFunc,
        scene_category: "game.stats".to_string(),
        params: vec![ApiParamSpec::pos(
            arg_name,
            ApiParamType::Number,
            true,
            "数值（位置参数）",
        )],
        outputs: vec![ApiPortSpec::new(
            "out_value",
            ApiParamType::Number,
            "更新后的数值",
        )],
        is_flow: true,
        description: desc.to_string(),
    }
}

fn stat_fn_0(id: &str, code_name: &str, desc: &str) -> ApiEntry {
    ApiEntry {
        id: id.to_string(),
        code_name: code_name.to_string(),
        entry_kind: ApiEntryKind::GameFunc,
        scene_category: "game.stats".to_string(),
        params: vec![],
        outputs: vec![ApiPortSpec::new("out_value", ApiParamType::Number, desc)],
        is_flow: false,
        description: desc.to_string(),
    }
}

fn additional_game_functions() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "show_blackscreen".to_string(),
            code_name: "ShowBlackscreen".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.graphics".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "color",
                    "color",
                    ApiParamType::Color,
                    false,
                    "遮罩颜色（默认纯黑，color=）",
                ),
                ApiParamSpec::named(
                    "delay",
                    "delay",
                    ApiParamType::Number,
                    false,
                    "开始前延迟（秒，delay=）",
                ),
                ApiParamSpec::named(
                    "fadein",
                    "fadein",
                    ApiParamType::Number,
                    false,
                    "淡入时间（秒，fadein=）",
                ),
                ApiParamSpec::named(
                    "duration",
                    "duration",
                    ApiParamType::Number,
                    false,
                    "保持黑屏时长（秒，duration=）",
                ),
                ApiParamSpec::named(
                    "fadeout",
                    "fadeout",
                    ApiParamType::Number,
                    false,
                    "淡出时间（秒，fadeout=）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "显示黑屏或纯色淡入淡出遮罩".to_string(),
        },
        ApiEntry {
            id: "get_snapshot_data".to_string(),
            code_name: "GetSnapshotData".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.snapshot".to_string(),
            params: vec![ApiParamSpec::pos(
                "image_reference",
                ApiParamType::String,
                true,
                "照片/快照引用字符串（位置参数）",
            )],
            outputs: vec![ApiPortSpec::typed_object(
                "out_data",
                ApiParamType::List,
                "List",
                "快照拍摄时的状态元数据 List",
            )],
            is_flow: false,
            description: "获取指定拍照快照的元数据列表（结构类似 _state）".to_string(),
        },
        ApiEntry {
            id: "get_all_snapshots".to_string(),
            code_name: "GetAllSnapshots".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.snapshot".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "deleted",
                    "deleted",
                    ApiParamType::Boolean,
                    false,
                    "是否包含已标记删除的快照（deleted=）",
                )
                .with_default(ApiDefaultValue::Bool(false))
                .omit_if_default(),
                ApiParamSpec::named(
                    "hidden",
                    "hidden",
                    ApiParamType::Boolean,
                    false,
                    "是否包含隐藏快照（hidden=）",
                )
                .with_default(ApiDefaultValue::Bool(false))
                .omit_if_default(),
            ],
            outputs: vec![ApiPortSpec::typed_object(
                "out_snapshots",
                ApiParamType::List,
                "List",
                "快照引用字符串列表",
            )],
            is_flow: false,
            description: "获取所有快照的图片引用列表".to_string(),
        },
        ApiEntry {
            id: "delete_snapshot".to_string(),
            code_name: "DeleteSnapshot".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.snapshot".to_string(),
            params: vec![ApiParamSpec::pos(
                "image_reference",
                ApiParamType::String,
                true,
                "要标记删除的快照引用（位置参数）",
            )],
            outputs: vec![],
            is_flow: true,
            description: "将指定快照标记为待删除".to_string(),
        },
        ApiEntry {
            id: "get_image_reference".to_string(),
            code_name: "GetImageReference".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.snapshot".to_string(),
            params: vec![ApiParamSpec::pos(
                "file_path",
                ApiParamType::String,
                true,
                "相对于项目目录的图片文件路径（位置参数）",
            )],
            outputs: vec![ApiPortSpec::new(
                "out_reference",
                ApiParamType::String,
                "图片引用字符串（纠正原文档 returns: null 笔误）",
            )],
            is_flow: false,
            description: "按项目相对路径获取可用于 Messenger 等界面的图片引用字符串".to_string(),
        },
    ]
}

fn graphics_and_audio_functions() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "set_graphics_option".to_string(),
            code_name: "SetGraphicsOption".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.graphics".to_string(),
            params: vec![
                ApiParamSpec::pos("option", ApiParamType::Enum, true, "图形选项名（位置参数）")
                    .with_enum("graphics_options"),
                ApiParamSpec::pos(
                    "value",
                    ApiParamType::Any,
                    true,
                    "选项值（MotionBlur 为 Boolean，其余为 Number）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "修改游戏图形设置选项".to_string(),
        },
        ApiEntry {
            id: "get_graphics_option".to_string(),
            code_name: "GetGraphicsOption".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.graphics".to_string(),
            params: vec![ApiParamSpec::pos(
                "option",
                ApiParamType::Enum,
                true,
                "图形选项名（位置参数）",
            )
            .with_enum("graphics_options")],
            outputs: vec![ApiPortSpec::new(
                "out_value",
                ApiParamType::Any,
                "图形选项当前值（Number 或 Boolean）",
            )],
            is_flow: false,
            description: "读取当前游戏图形设置选项值".to_string(),
        },
        ApiEntry {
            id: "stop_audio".to_string(),
            code_name: "StopAudio".to_string(),
            entry_kind: ApiEntryKind::GameFunc,
            scene_category: "game.audio".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "audio_instance_id",
                    ApiParamType::Number,
                    true,
                    "Audio.Play() 返回的实例 ID（位置参数）",
                ),
                ApiParamSpec::pos(
                    "fade_out_time",
                    ApiParamType::Number,
                    false,
                    "可选淡出时间（秒，位置参数）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "停止正在播放的自定义音频实例".to_string(),
        },
    ]
}
