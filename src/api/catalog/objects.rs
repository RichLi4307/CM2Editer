//! 官方对象系统构造函数与方法声明（Common + 18 类官方对象）
//!
//! 严格遵循 `docs/kb/documentation_part_004.md`：
//! - 官方不存在任何 `.Destroy()` 方法（所有对象按引用计数置 `null` 或上下文退出自动销毁）；
//! - 严格区分位置参数（无 `=`）与命名参数（带 `=`，原样保留小写键名）；
//! - 无参读 / 有参写属性方法统一使用单个可选位置参数。

use super::types::{
    ApiDefaultValue, ApiEntry, ApiEntryKind, ApiParamSpec, ApiParamType, ApiPortSpec,
};

/// 返回全部官方对象构造函数与方法条目
pub(crate) fn entries() -> Vec<ApiEntry> {
    let mut list = Vec::new();
    list.extend(common_methods());
    list.extend(list_entries());
    list.extend(thread_entries());
    list.extend(listener_entries());
    list.extend(event_listener_entries());
    list.extend(mission_panel_entries());
    list.extend(mission_menu_item_entries());
    list.extend(area_entries());
    list.extend(zone_entries());
    list.extend(condition_entries());
    list.extend(item_condition_entries());
    list.extend(interact_area_entries());
    list.extend(text_entries());
    list.extend(messenger_chat_entries());
    list.extend(audio_entries());
    list.extend(gallery_entries());
    list.extend(snapshot_entries());
    list.extend(npc_entries());
    list.extend(input_entries());
    list
}

#[allow(clippy::too_many_arguments)]
fn obj_method(
    id: &str,
    object_type: &str,
    code_name: &str,
    scene_category: &str,
    params: Vec<ApiParamSpec>,
    outputs: Vec<ApiPortSpec>,
    is_flow: bool,
    description: &str,
) -> ApiEntry {
    ApiEntry {
        id: id.to_string(),
        code_name: code_name.to_string(),
        entry_kind: ApiEntryKind::Method(object_type.to_string()),
        scene_category: scene_category.to_string(),
        params,
        outputs,
        is_flow,
        description: description.to_string(),
    }
}

fn rw_prop(
    id: &str,
    object_type: &str,
    code_name: &str,
    scene_category: &str,
    param_name: &str,
    value_type: ApiParamType,
    description: &str,
) -> ApiEntry {
    obj_method(
        id,
        object_type,
        code_name,
        scene_category,
        vec![ApiParamSpec::pos(
            param_name,
            value_type,
            false,
            "可选新值；省略时仅读取当前值",
        )],
        vec![ApiPortSpec::new("out_value", value_type, description)],
        true,
        description,
    )
}

fn common_methods() -> Vec<ApiEntry> {
    vec![obj_method(
        "common_function_exists",
        "Common",
        "FunctionExists",
        "objects.common",
        vec![ApiParamSpec::pos(
            "function_name",
            ApiParamType::String,
            true,
            "要检查的引擎/扩展对象方法名",
        )],
        vec![ApiPortSpec::new(
            "out_exists",
            ApiParamType::Boolean,
            "对象是否拥有该内置/扩展方法",
        )],
        false,
        "检查对象是否拥有指定引擎内置或 C# 扩展方法（不适用于脚本嵌套标签）",
    )]
}

fn list_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_list".to_string(),
            code_name: "CreateList".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "objects.list".to_string(),
            params: vec![
                ApiParamSpec::variadic(
                    "items",
                    ApiParamType::Any,
                    "初始 0 基位置元素（变长位置参数）",
                ),
                ApiParamSpec::expanded_map(
                    "named_items",
                    "初始命名键值对（展开为 k=v）",
                ),
            ],
            outputs: vec![ApiPortSpec::typed_object(
                "out_list",
                ApiParamType::List,
                "List",
                "新创建的官方 List 对象",
            )],
            is_flow: false,
            description: "创建一个 List（支持位置元素与 k=v 命名键混用）".to_string(),
        },
        ApiEntry {
            id: "copy_list".to_string(),
            code_name: "Copy".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "objects.list".to_string(),
            params: vec![
                ApiParamSpec::pos("list_to_copy", ApiParamType::List, true, "源 List"),
                ApiParamSpec::pos(
                    "deep_copy",
                    ApiParamType::Boolean,
                    false,
                    "是否深拷贝嵌套 List（位置参数）",
                )
                .with_default(ApiDefaultValue::Bool(false))
                .omit_if_default(),
            ],
            outputs: vec![ApiPortSpec::typed_object(
                "out_list",
                ApiParamType::List,
                "List",
                "复制得到的新 List",
            )],
            is_flow: false,
            description: "复制一个 List（可选深拷贝）".to_string(),
        },
        ApiEntry {
            id: "create_list_from_json".to_string(),
            code_name: "CreateListFromJson".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "objects.list".to_string(),
            params: vec![ApiParamSpec::named(
                "file",
                "file",
                ApiParamType::String,
                true,
                "相对于项目目录的 JSON 文件路径（file=）",
            )],
            outputs: vec![ApiPortSpec::typed_object(
                "out_list",
                ApiParamType::List,
                "List",
                "解析得到的 List",
            )],
            is_flow: false,
            description: "从项目相对路径 JSON 文件加载并创建 List".to_string(),
        },
        obj_method(
            "list_insert",
            "List",
            "Insert",
            "objects.list",
            vec![
                ApiParamSpec::named(
                    "index",
                    "index",
                    ApiParamType::Number,
                    false,
                    "可选插入数字索引（省略时追加到末尾，index=）",
                ),
                ApiParamSpec::variadic(
                    "values",
                    ApiParamType::Any,
                    "要插入的一个或多个值（变长位置参数）",
                ),
            ],
            vec![],
            true,
            "在指定数字索引插入元素，或省略 index= 追加到连续数字末尾",
        ),
        obj_method(
            "list_remove",
            "List",
            "Remove",
            "objects.list",
            vec![
                ApiParamSpec::named(
                    "index",
                    "index",
                    ApiParamType::Number,
                    false,
                    "可选起始移除数字索引（省略时从末尾移除，index=）",
                ),
                ApiParamSpec::named(
                    "count",
                    "count",
                    ApiParamType::Number,
                    false,
                    "可选移除数量（默认 1，count=）",
                )
                .with_default(ApiDefaultValue::Number(1.0))
                .omit_if_default(),
            ],
            vec![],
            true,
            "按数字索引移除元素并前移后续项（删除字符串键须赋值 list[key] = null）",
        ),
        obj_method(
            "list_count",
            "List",
            "Count",
            "objects.list",
            vec![],
            vec![ApiPortSpec::new(
                "out_count",
                ApiParamType::Number,
                "从 0 开始连续数字索引的长度（遇 null 空洞停止）",
            )],
            false,
            "统计从 0 开始的连续数字索引元素个数（不统计字符串键）",
        ),
        obj_method(
            "list_contains",
            "List",
            "Contains",
            "objects.list",
            vec![ApiParamSpec::pos(
                "value",
                ApiParamType::Any,
                true,
                "要检查的值（位置参数）",
            )],
            vec![ApiPortSpec::new(
                "out_contains",
                ApiParamType::Boolean,
                "列表中是否包含该值",
            )],
            false,
            "检查 List 中是否包含指定值",
        ),
        obj_method(
            "list_index_of",
            "List",
            "IndexOf",
            "objects.list",
            vec![ApiParamSpec::pos(
                "value",
                ApiParamType::Any,
                true,
                "要查找的值（位置参数）",
            )],
            vec![ApiPortSpec::new(
                "out_key",
                ApiParamType::String,
                "首次出现该值的字符串键；不存在返回 null",
            )],
            false,
            "查找值在 List 中首次出现的键名（始终返回 String 或 null）",
        ),
        obj_method(
            "list_keys",
            "List",
            "Keys",
            "objects.list",
            vec![ApiParamSpec::pos(
                "include_all",
                ApiParamType::Boolean,
                false,
                "是否包含从 0 开始的连续数字索引（位置参数，默认 false）",
            )
            .with_default(ApiDefaultValue::Bool(false))
            .omit_if_default()],
            vec![ApiPortSpec::typed_object(
                "out_keys",
                ApiParamType::List,
                "List",
                "包含键名的 0 基新 List",
            )],
            false,
            "返回 List 中键名的列表（默认仅含非连续数字的键，传 true 包含全部）",
        ),
    ]
}

fn thread_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_thread".to_string(),
            code_name: "CreateThread".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "threading".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "label_name",
                    ApiParamType::String,
                    true,
                    "入口标签名（位置参数）",
                ),
                ApiParamSpec::variadic(
                    "args",
                    ApiParamType::Any,
                    "可选匿名位置参数（进入目标作用域 _args）",
                ),
                ApiParamSpec::expanded_map(
                    "params",
                    "可选传递给入口标签的命名参数表",
                ),
            ],
            outputs: vec![ApiPortSpec::object(
                "out_thread",
                "Thread",
                "新创建的 Thread 对象（立即执行一次入口标签）",
            )],
            is_flow: true,
            description: "创建线程对象并立即执行一次目标标签".to_string(),
        },
        obj_method(
            "thread_goto",
            "Thread",
            "Goto",
            "threading",
            vec![
                ApiParamSpec::pos(
                    "label_name",
                    ApiParamType::String,
                    true,
                    "目标标签名（位置参数）",
                ),
                ApiParamSpec::variadic(
                    "args",
                    ApiParamType::Any,
                    "可选匿名位置参数（进入目标作用域 _args）",
                ),
                ApiParamSpec::expanded_map(
                    "params",
                    "可选传递给目标标签的命名参数表",
                ),
            ],
            vec![],
            true,
            "安排线程在下一帧跳转到目标标签（销毁旧同级上下文及其引用，不立即中断当前语句后续代码）",
        ),
        obj_method(
            "thread_get_label",
            "Thread",
            "GetLabel",
            "threading",
            vec![],
            vec![ApiPortSpec::new(
                "out_label",
                ApiParamType::String,
                "线程当前所在标签名称",
            )],
            false,
            "获取线程当前正在执行的标签名",
        ),
    ]
}

fn listener_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_listener".to_string(),
            code_name: "CreateListener".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "threading".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "label_name",
                    ApiParamType::String,
                    true,
                    "每帧回调的标签名（位置参数）",
                ),
                ApiParamSpec::variadic(
                    "args",
                    ApiParamType::Any,
                    "可选匿名位置参数（进入目标作用域 _args）",
                ),
                ApiParamSpec::expanded_map(
                    "params",
                    "可选传递给监听器的命名参数表",
                ),
            ],
            outputs: vec![ApiPortSpec::object(
                "out_listener",
                "Listener",
                "Listener 句柄对象（引用归零时销毁）",
            )],
            is_flow: true,
            description: "在标签定义所在作用域创建每帧执行一次的监听器".to_string(),
        },
        ApiEntry {
            id: "create_listener_local".to_string(),
            code_name: "CreateListenerLocal".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "threading".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "label_name",
                    ApiParamType::String,
                    true,
                    "每帧回调的标签名（位置参数）",
                ),
                ApiParamSpec::variadic(
                    "args",
                    ApiParamType::Any,
                    "可选匿名位置参数（进入目标作用域 _args）",
                ),
                ApiParamSpec::expanded_map(
                    "params",
                    "可选传递给监听器的命名参数表",
                ),
            ],
            outputs: vec![ApiPortSpec::object(
                "out_listener",
                "Listener",
                "局部 Listener 句柄对象（随调用方父作用域销毁而强制销毁）",
            )],
            is_flow: true,
            description: "在调用所在作用域创建每帧监听器（可直接访问父作用域局部变量）".to_string(),
        },
    ]
}

fn event_listener_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_event_listener".to_string(),
            code_name: "CreateEventListener".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "events".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "label_name",
                    ApiParamType::String,
                    true,
                    "事件触发时调用的标签名（位置参数）",
                ),
                ApiParamSpec::pos(
                    "event_name",
                    ApiParamType::String,
                    true,
                    "要监听的事件名称（位置参数）",
                ),
                ApiParamSpec::variadic(
                    "args",
                    ApiParamType::Any,
                    "可选匿名位置参数（进入目标作用域 _args）",
                ),
                ApiParamSpec::expanded_map(
                    "params",
                    "可选传递给事件回调的命名参数表",
                ),
            ],
            outputs: vec![ApiPortSpec::object(
                "out_listener",
                "EventListener",
                "EventListener 句柄对象",
            )],
            is_flow: true,
            description: "创建事件监听器：SetEvent 时立即同步执行，回调内自动注入 _eventdata 与 _eventname"
                .to_string(),
        },
        ApiEntry {
            id: "create_event_listener_local".to_string(),
            code_name: "CreateEventListenerLocal".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "events".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "label_name",
                    ApiParamType::String,
                    true,
                    "事件触发时调用的标签名（位置参数）",
                ),
                ApiParamSpec::pos(
                    "event_name",
                    ApiParamType::String,
                    true,
                    "要监听的事件名称（位置参数）",
                ),
                ApiParamSpec::variadic(
                    "args",
                    ApiParamType::Any,
                    "可选匿名位置参数（进入目标作用域 _args）",
                ),
                ApiParamSpec::expanded_map(
                    "params",
                    "可选传递给事件回调的命名参数表",
                ),
            ],
            outputs: vec![ApiPortSpec::object(
                "out_listener",
                "EventListener",
                "局部 EventListener 句柄对象（随父作用域销毁）",
            )],
            is_flow: true,
            description:
                "在调用所在作用域创建事件监听器：SetEvent 时立即同步执行，回调内自动注入 _eventdata 与 _eventname"
                    .to_string(),
        },
    ]
}

fn mission_panel_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_mission_panel".to_string(),
            code_name: "CreateMissionPanel".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "ui.mission_panel".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::object(
                "out_panel",
                "MissionPanel",
                "新创建的 MissionPanel HUD 对象",
            )],
            is_flow: true,
            description: "创建一个任务提示面板 HUD 对象".to_string(),
        },
        obj_method(
            "mission_panel_set_text",
            "MissionPanel",
            "SetText",
            "ui.mission_panel",
            vec![ApiParamSpec::pos("text", ApiParamType::String, true, "任务提示文本")],
            vec![],
            true,
            "设置任务面板主文本",
        ),
        obj_method(
            "mission_panel_set_rp_text",
            "MissionPanel",
            "SetRPText",
            "ui.mission_panel",
            vec![ApiParamSpec::pos("text", ApiParamType::String, true, "RP 提示文本")],
            vec![],
            true,
            "设置任务面板 RP 文本",
        ),
        obj_method(
            "mission_panel_set_visible",
            "MissionPanel",
            "SetVisible",
            "ui.mission_panel",
            vec![ApiParamSpec::pos("visible", ApiParamType::Boolean, true, "是否可见")],
            vec![],
            true,
            "设置任务面板是否显示",
        ),
        obj_method(
            "mission_panel_set_gauge_visible",
            "MissionPanel",
            "SetGaugeVisible",
            "ui.mission_panel",
            vec![ApiParamSpec::pos("visible", ApiParamType::Boolean, true, "是否显示进度条")],
            vec![],
            true,
            "设置任务面板进度条可见性",
        ),
        obj_method(
            "mission_panel_set_gauge_progress",
            "MissionPanel",
            "SetGaugeProgress",
            "ui.mission_panel",
            vec![ApiParamSpec::pos("progress", ApiParamType::Number, true, "进度值 (0..1)")],
            vec![],
            true,
            "设置任务面板进度条当前进度",
        ),
        obj_method(
            "mission_panel_get_text",
            "MissionPanel",
            "GetText",
            "ui.mission_panel",
            vec![],
            vec![ApiPortSpec::new("out_text", ApiParamType::String, "当前主文本")],
            false,
            "读取任务面板主文本",
        ),
        obj_method(
            "mission_panel_get_rp_text",
            "MissionPanel",
            "GetRPText",
            "ui.mission_panel",
            vec![],
            vec![ApiPortSpec::new("out_text", ApiParamType::String, "当前 RP 文本")],
            false,
            "读取任务面板 RP 文本",
        ),
        obj_method(
            "mission_panel_get_visible",
            "MissionPanel",
            "GetVisible",
            "ui.mission_panel",
            vec![],
            vec![ApiPortSpec::new("out_visible", ApiParamType::Boolean, "面板当前可见性")],
            false,
            "读取任务面板可见性",
        ),
        obj_method(
            "mission_panel_get_gauge_visible",
            "MissionPanel",
            "GetGaugeVisible",
            "ui.mission_panel",
            vec![],
            vec![ApiPortSpec::new("out_visible", ApiParamType::Boolean, "进度条当前可见性")],
            false,
            "读取任务面板进度条可见性",
        ),
        obj_method(
            "mission_panel_get_gauge_progress",
            "MissionPanel",
            "GetGaugeProgress",
            "ui.mission_panel",
            vec![],
            vec![ApiPortSpec::new("out_progress", ApiParamType::Number, "当前进度值")],
            false,
            "读取任务面板进度条当前进度",
        ),
    ]
}

fn mission_menu_item_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_mission_menu_item".to_string(),
            code_name: "CreateMissionMenuItem".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "ui.mission_menu".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::object(
                "out_menu_item",
                "MissionMenuItem",
                "新创建的 Tab 任务菜单条目对象",
            )],
            is_flow: true,
            description: "在游戏 Tab 任务菜单中创建一个任务条目".to_string(),
        },
        obj_method(
            "mission_menu_set_text",
            "MissionMenuItem",
            "SetText",
            "ui.mission_menu",
            vec![ApiParamSpec::pos("text", ApiParamType::String, true, "菜单条目主文本")],
            vec![],
            true,
            "设置菜单条目主文本",
        ),
        obj_method(
            "mission_menu_get_text",
            "MissionMenuItem",
            "GetText",
            "ui.mission_menu",
            vec![],
            vec![ApiPortSpec::new("out_text", ApiParamType::String, "菜单条目主文本")],
            false,
            "读取菜单条目主文本",
        ),
        obj_method(
            "mission_menu_set_rp_text",
            "MissionMenuItem",
            "SetRPText",
            "ui.mission_menu",
            vec![ApiParamSpec::pos("text", ApiParamType::String, true, "RP 文本")],
            vec![],
            true,
            "设置菜单条目 RP 文本",
        ),
        obj_method(
            "mission_menu_get_rp_text",
            "MissionMenuItem",
            "GetRPText",
            "ui.mission_menu",
            vec![],
            vec![ApiPortSpec::new("out_text", ApiParamType::String, "RP 文本")],
            false,
            "读取菜单条目 RP 文本",
        ),
        obj_method(
            "mission_menu_set_cleared",
            "MissionMenuItem",
            "SetCleared",
            "ui.mission_menu",
            vec![ApiParamSpec::pos(
                "cleared_marker",
                ApiParamType::Boolean,
                true,
                "是否显示已通关标记",
            )],
            vec![],
            true,
            "设置菜单条目已通关标记",
        ),
        obj_method(
            "mission_menu_get_cleared",
            "MissionMenuItem",
            "GetCleared",
            "ui.mission_menu",
            vec![],
            vec![ApiPortSpec::new(
                "out_cleared",
                ApiParamType::Boolean,
                "是否已显示通关标记",
            )],
            false,
            "读取菜单条目已通关标记",
        ),
        obj_method(
            "mission_menu_set_mark",
            "MissionMenuItem",
            "SetMark",
            "ui.mission_menu",
            vec![ApiParamSpec::pos("mark", ApiParamType::Boolean, true, "是否追踪高亮标记")],
            vec![],
            true,
            "设置菜单条目追踪标记状态",
        ),
        obj_method(
            "mission_menu_get_mark",
            "MissionMenuItem",
            "GetMark",
            "ui.mission_menu",
            vec![],
            vec![ApiPortSpec::new("out_mark", ApiParamType::Boolean, "当前追踪标记状态")],
            false,
            "读取菜单条目追踪标记状态",
        ),
        obj_method(
            "mission_menu_set_clears",
            "MissionMenuItem",
            "SetClears",
            "ui.mission_menu",
            vec![ApiParamSpec::pos(
                "clears",
                ApiParamType::Any,
                true,
                "通关次数（Number 或 String）",
            )],
            vec![],
            true,
            "设置菜单条目通关次数显示",
        ),
        obj_method(
            "mission_menu_get_clears",
            "MissionMenuItem",
            "GetClears",
            "ui.mission_menu",
            vec![],
            vec![ApiPortSpec::new("out_clears", ApiParamType::String, "通关次数文本")],
            false,
            "读取菜单条目通关次数文本",
        ),
        obj_method(
            "mission_menu_set_max_rp",
            "MissionMenuItem",
            "SetMaxRP",
            "ui.mission_menu",
            vec![ApiParamSpec::pos(
                "max_rp",
                ApiParamType::Any,
                true,
                "最大 RP（Number 或 String；开启 AutoColor 时 Number 会自动配色）",
            )],
            vec![],
            true,
            "设置菜单条目最大 RP 数值或文本",
        ),
        obj_method(
            "mission_menu_get_max_rp",
            "MissionMenuItem",
            "GetMaxRP",
            "ui.mission_menu",
            vec![],
            vec![ApiPortSpec::new("out_max_rp", ApiParamType::String, "最大 RP 文本")],
            false,
            "读取菜单条目最大 RP 文本",
        ),
        obj_method(
            "mission_menu_auto_color",
            "MissionMenuItem",
            "AutoColor",
            "ui.mission_menu",
            vec![ApiParamSpec::pos(
                "value",
                ApiParamType::Boolean,
                true,
                "是否根据 SetMaxRP 自动应用官方配色",
            )],
            vec![ApiPortSpec::new(
                "out_enabled",
                ApiParamType::Boolean,
                "是否成功启用自动配色",
            )],
            true,
            "开关根据 SetMaxRP(Number) 自动应用官方配色方案",
        ),
        obj_method(
            "mission_menu_set_background_color",
            "MissionMenuItem",
            "SetBackgroundColor",
            "ui.mission_menu",
            vec![
                ApiParamSpec::pos("color1", ApiParamType::Color, true, "渐变起始 Color"),
                ApiParamSpec::pos("color2", ApiParamType::Color, true, "渐变结束 Color"),
            ],
            vec![],
            true,
            "设置菜单条目背景双色渐变",
        ),
        obj_method(
            "mission_menu_set_max_rp_color",
            "MissionMenuItem",
            "SetMaxRPColor",
            "ui.mission_menu",
            vec![
                ApiParamSpec::pos("color1", ApiParamType::Color, true, "渐变起始 Color"),
                ApiParamSpec::pos("color2", ApiParamType::Color, true, "渐变结束 Color"),
            ],
            vec![],
            true,
            "设置菜单条目 MaxRP 文本双色渐变",
        ),
        obj_method(
            "mission_menu_set_stages",
            "MissionMenuItem",
            "SetStages",
            "ui.mission_menu",
            vec![
                ApiParamSpec::pos("stage1", ApiParamType::Enum, true, "关联场景名称")
                    .with_enum("stage_types"),
                ApiParamSpec::variadic(
                    "more_stages",
                    ApiParamType::Enum,
                    "更多关联场景名称（变长位置参数）",
                )
                .with_enum("stage_types"),
            ],
            vec![],
            true,
            "设置菜单条目关联的场景列表（变长位置参数）",
        ),
        obj_method(
            "mission_menu_set_stages_list",
            "MissionMenuItem",
            "SetStages",
            "ui.mission_menu",
            vec![ApiParamSpec::pos(
                "stages",
                ApiParamType::List,
                true,
                "包含场景名称的 List（位置参数）",
            )],
            vec![],
            true,
            "通过场景名 List 设置菜单条目关联的场景",
        ),
    ]
}

fn area_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_area_sphere".to_string(),
            code_name: "CreateArea".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "world.area".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "type",
                    "type",
                    ApiParamType::String,
                    true,
                    "区域形状（固定 \"sphere\"，type=）",
                )
                .with_default(ApiDefaultValue::String("sphere".to_string())),
                ApiParamSpec::named("stage", "stage", ApiParamType::Enum, true, "场景名（stage=）")
                    .with_enum("stage_types"),
                ApiParamSpec::named("x", "x", ApiParamType::Number, true, "中心 X（x=）"),
                ApiParamSpec::named("y", "y", ApiParamType::Number, true, "中心 Y（y=）"),
                ApiParamSpec::named("z", "z", ApiParamType::Number, true, "中心 Z（z=）"),
                ApiParamSpec::named("r", "r", ApiParamType::Number, true, "半径（r=）"),
                ApiParamSpec::named(
                    "outline",
                    "outline",
                    ApiParamType::Boolean,
                    false,
                    "是否显示边框（outline=）",
                ),
                ApiParamSpec::named(
                    "compass",
                    "compass",
                    ApiParamType::Any,
                    false,
                    "罗盘显示布尔值或自定义图标相对路径（默认 true，compass=）",
                )
                .with_default(ApiDefaultValue::Bool(true))
                .omit_if_default(),
            ],
            outputs: vec![ApiPortSpec::object("out_area", "Area", "球形 Area 对象")],
            is_flow: true,
            description: "创建球形区域对象".to_string(),
        },
        ApiEntry {
            id: "create_area_cylinder".to_string(),
            code_name: "CreateArea".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "world.area".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "type",
                    "type",
                    ApiParamType::String,
                    true,
                    "区域形状（固定 \"cylinder\"，type=）",
                )
                .with_default(ApiDefaultValue::String("cylinder".to_string())),
                ApiParamSpec::named("stage", "stage", ApiParamType::Enum, true, "场景名（stage=）")
                    .with_enum("stage_types"),
                ApiParamSpec::named("x", "x", ApiParamType::Number, true, "底部中心 X（x=）"),
                ApiParamSpec::named("y", "y", ApiParamType::Number, true, "底部中心 Y（y=）"),
                ApiParamSpec::named("z", "z", ApiParamType::Number, true, "底部中心 Z（z=）"),
                ApiParamSpec::named("r", "r", ApiParamType::Number, true, "半径（r=）"),
                ApiParamSpec::named("h", "h", ApiParamType::Number, true, "高度（h=）"),
                ApiParamSpec::named(
                    "outline",
                    "outline",
                    ApiParamType::Boolean,
                    false,
                    "是否显示边框（outline=）",
                ),
                ApiParamSpec::named(
                    "compass",
                    "compass",
                    ApiParamType::Any,
                    false,
                    "罗盘显示布尔值或自定义图标相对路径（默认 true，compass=）",
                )
                .with_default(ApiDefaultValue::Bool(true))
                .omit_if_default(),
            ],
            outputs: vec![ApiPortSpec::object("out_area", "Area", "圆柱形 Area 对象")],
            is_flow: true,
            description: "创建圆柱形区域对象".to_string(),
        },
        ApiEntry {
            id: "create_area_cuboid".to_string(),
            code_name: "CreateArea".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "world.area".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "type",
                    "type",
                    ApiParamType::String,
                    true,
                    "区域形状（固定 \"cuboid\"，type=）",
                )
                .with_default(ApiDefaultValue::String("cuboid".to_string())),
                ApiParamSpec::named("stage", "stage", ApiParamType::Enum, true, "场景名（stage=）")
                    .with_enum("stage_types"),
                ApiParamSpec::named("x1", "x1", ApiParamType::Number, true, "起点 X1（x1=）"),
                ApiParamSpec::named("y1", "y1", ApiParamType::Number, true, "起点 Y1（y1=）"),
                ApiParamSpec::named("z1", "z1", ApiParamType::Number, true, "起点 Z1（z1=）"),
                ApiParamSpec::named("x2", "x2", ApiParamType::Number, true, "终点 X2（x2=）"),
                ApiParamSpec::named("y2", "y2", ApiParamType::Number, true, "终点 Y2（y2=）"),
                ApiParamSpec::named("z2", "z2", ApiParamType::Number, true, "终点 Z2（z2=）"),
                ApiParamSpec::named("w", "w", ApiParamType::Number, true, "宽度（w=）"),
                ApiParamSpec::named("h", "h", ApiParamType::Number, true, "高度（h=）"),
                ApiParamSpec::named(
                    "outline",
                    "outline",
                    ApiParamType::Boolean,
                    false,
                    "是否显示边框（outline=）",
                ),
                ApiParamSpec::named(
                    "compass",
                    "compass",
                    ApiParamType::Any,
                    false,
                    "罗盘显示布尔值或自定义图标相对路径（默认 true，compass=）",
                )
                .with_default(ApiDefaultValue::Bool(true))
                .omit_if_default(),
            ],
            outputs: vec![ApiPortSpec::object("out_area", "Area", "长方体 Area 对象")],
            is_flow: true,
            description: "创建长方体区域对象".to_string(),
        },
        obj_method(
            "area_set_visible",
            "Area",
            "SetVisible",
            "world.area",
            vec![ApiParamSpec::pos("visible", ApiParamType::Boolean, true, "是否可见")],
            vec![],
            true,
            "设置区域可见性",
        ),
        obj_method(
            "area_set_color",
            "Area",
            "SetColor",
            "world.area",
            vec![
                ApiParamSpec::pos("red", ApiParamType::Number, true, "红色 (0..1)"),
                ApiParamSpec::pos("green", ApiParamType::Number, true, "绿色 (0..1)"),
                ApiParamSpec::pos("blue", ApiParamType::Number, true, "蓝色 (0..1)"),
                ApiParamSpec::pos("alpha", ApiParamType::Number, false, "可选透明度 (0..1)"),
            ],
            vec![],
            true,
            "按 RGBA 位置参数设置区域颜色",
        ),
        obj_method(
            "area_set_color_list",
            "Area",
            "SetColor",
            "world.area",
            vec![ApiParamSpec::pos("color", ApiParamType::Color, true, "Color 列表")],
            vec![],
            true,
            "按 Color 列表设置区域颜色",
        ),
        obj_method(
            "area_set_outline",
            "Area",
            "SetOutline",
            "world.area",
            vec![ApiParamSpec::pos("visible", ApiParamType::Boolean, true, "是否显示边框")],
            vec![],
            true,
            "设置区域边框可见性",
        ),
        obj_method(
            "area_set_compass",
            "Area",
            "SetCompass",
            "world.area",
            vec![ApiParamSpec::pos("visible", ApiParamType::Boolean, true, "是否在罗盘显示")],
            vec![],
            true,
            "设置区域罗盘图标可见性",
        ),
        obj_method(
            "area_inside",
            "Area",
            "Inside",
            "world.area",
            vec![],
            vec![ApiPortSpec::new("out_inside", ApiParamType::Boolean, "玩家是否在区域内")],
            false,
            "检测玩家当前是否在区域内",
        ),
        obj_method(
            "area_inside_coords",
            "Area",
            "Inside",
            "world.area",
            vec![
                ApiParamSpec::named("stage", "stage", ApiParamType::Enum, true, "场景名（stage=）")
                    .with_enum("stage_types"),
                ApiParamSpec::named("x", "x", ApiParamType::Number, true, "X（x=）"),
                ApiParamSpec::named("y", "y", ApiParamType::Number, true, "Y（y=）"),
                ApiParamSpec::named("z", "z", ApiParamType::Number, true, "Z（z=）"),
            ],
            vec![ApiPortSpec::new("out_inside", ApiParamType::Boolean, "指定坐标是否在区域内")],
            false,
            "检测指定场景坐标是否在区域内",
        ),
        obj_method(
            "area_inside_pos",
            "Area",
            "Inside",
            "world.area",
            vec![ApiParamSpec::pos("position", ApiParamType::List, true, "Position 列表")],
            vec![ApiPortSpec::new("out_inside", ApiParamType::Boolean, "指定位置是否在区域内")],
            false,
            "检测指定 Position 列表坐标是否在区域内",
        ),
        obj_method(
            "area_distance",
            "Area",
            "Distance",
            "world.area",
            vec![],
            vec![ApiPortSpec::new("out_distance", ApiParamType::Number, "玩家到区域距离")],
            false,
            "计算玩家到区域的距离",
        ),
        obj_method(
            "area_distance_coords",
            "Area",
            "Distance",
            "world.area",
            vec![
                ApiParamSpec::named("stage", "stage", ApiParamType::Enum, true, "场景名（stage=）")
                    .with_enum("stage_types"),
                ApiParamSpec::named("x", "x", ApiParamType::Number, true, "X（x=）"),
                ApiParamSpec::named("y", "y", ApiParamType::Number, true, "Y（y=）"),
                ApiParamSpec::named("z", "z", ApiParamType::Number, true, "Z（z=）"),
            ],
            vec![ApiPortSpec::new("out_distance", ApiParamType::Number, "指定坐标到区域距离")],
            false,
            "计算指定场景坐标到区域的距离",
        ),
        obj_method(
            "area_distance_pos",
            "Area",
            "Distance",
            "world.area",
            vec![ApiParamSpec::pos("position", ApiParamType::List, true, "Position 列表")],
            vec![ApiPortSpec::new("out_distance", ApiParamType::Number, "指定位置到区域距离")],
            false,
            "计算指定 Position 列表到区域的距离",
        ),
    ]
}

fn zone_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_zone".to_string(),
            code_name: "CreateZone".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "world.zone".to_string(),
            params: vec![ApiParamSpec::variadic(
                "areas",
                ApiParamType::Object,
                "一个或多个 Area 对象（或单个 Area List）",
            )
            .with_object_type("Area")],
            outputs: vec![ApiPortSpec::object("out_zone", "Zone", "组合后的 Zone 对象")],
            is_flow: true,
            description: "将一个或多个 Area（或 Area 列表）组合为 Zone 对象".to_string(),
        },
        ApiEntry {
            id: "create_zone_list".to_string(),
            code_name: "CreateZone".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "world.zone".to_string(),
            params: vec![ApiParamSpec::pos(
                "areas",
                ApiParamType::List,
                true,
                "包含 Area 对象的列表（位置参数）",
            )],
            outputs: vec![ApiPortSpec::object("out_zone", "Zone", "组合后的 Zone 对象")],
            is_flow: true,
            description: "通过 Area 列表创建 Zone 对象（List 重载）".to_string(),
        },
        obj_method(
            "zone_set_visible",
            "Zone",
            "SetVisible",
            "world.zone",
            vec![ApiParamSpec::pos("visible", ApiParamType::Boolean, true, "是否可见")],
            vec![],
            true,
            "设置 Zone 内所有 Area 的可见性",
        ),
        obj_method(
            "zone_set_color",
            "Zone",
            "SetColor",
            "world.zone",
            vec![
                ApiParamSpec::pos("red", ApiParamType::Number, true, "红色 (0..1)"),
                ApiParamSpec::pos("green", ApiParamType::Number, true, "绿色 (0..1)"),
                ApiParamSpec::pos("blue", ApiParamType::Number, true, "蓝色 (0..1)"),
                ApiParamSpec::pos("alpha", ApiParamType::Number, false, "可选透明度 (0..1)"),
            ],
            vec![],
            true,
            "按 RGBA 位置参数设置 Zone 颜色",
        ),
        obj_method(
            "zone_set_color_list",
            "Zone",
            "SetColor",
            "world.zone",
            vec![ApiParamSpec::pos("color", ApiParamType::Color, true, "Color 列表")],
            vec![],
            true,
            "按 Color 列表设置 Zone 颜色",
        ),
        obj_method(
            "zone_inside",
            "Zone",
            "Inside",
            "world.zone",
            vec![],
            vec![ApiPortSpec::new("out_inside", ApiParamType::Boolean, "玩家是否在 Zone 内")],
            false,
            "检测玩家是否在 Zone 任一 Area 内",
        ),
        obj_method(
            "zone_inside_coords",
            "Zone",
            "Inside",
            "world.zone",
            vec![
                ApiParamSpec::named("stage", "stage", ApiParamType::Enum, true, "场景名（stage=）")
                    .with_enum("stage_types"),
                ApiParamSpec::named("x", "x", ApiParamType::Number, true, "X（x=）"),
                ApiParamSpec::named("y", "y", ApiParamType::Number, true, "Y（y=）"),
                ApiParamSpec::named("z", "z", ApiParamType::Number, true, "Z（z=）"),
            ],
            vec![ApiPortSpec::new("out_inside", ApiParamType::Boolean, "指定坐标是否在 Zone 内")],
            false,
            "检测指定场景坐标是否在 Zone 内",
        ),
        obj_method(
            "zone_inside_pos",
            "Zone",
            "Inside",
            "world.zone",
            vec![ApiParamSpec::pos("position", ApiParamType::List, true, "Position 列表")],
            vec![ApiPortSpec::new("out_inside", ApiParamType::Boolean, "指定位置是否在 Zone 内")],
            false,
            "检测指定 Position 列表是否在 Zone 内",
        ),
        obj_method(
            "zone_distance_to_last",
            "Zone",
            "DistanceToLastPosition",
            "world.zone",
            vec![],
            vec![ApiPortSpec::new(
                "out_distance",
                ApiParamType::Number,
                "玩家到上次 Inside() 命中 Area 的距离",
            )],
            false,
            "计算玩家到上一次 Inside() 命中 Area 的距离",
        ),
        obj_method(
            "zone_distance_to_last_coords",
            "Zone",
            "DistanceToLastPosition",
            "world.zone",
            vec![
                ApiParamSpec::named("stage", "stage", ApiParamType::Enum, true, "场景名（stage=）")
                    .with_enum("stage_types"),
                ApiParamSpec::named("x", "x", ApiParamType::Number, true, "X（x=）"),
                ApiParamSpec::named("y", "y", ApiParamType::Number, true, "Y（y=）"),
                ApiParamSpec::named("z", "z", ApiParamType::Number, true, "Z（z=）"),
            ],
            vec![ApiPortSpec::new(
                "out_distance",
                ApiParamType::Number,
                "指定坐标到上次命中 Area 的距离",
            )],
            false,
            "计算指定坐标到上一次 Inside() 命中 Area 的距离",
        ),
        obj_method(
            "zone_distance_to_last_pos",
            "Zone",
            "DistanceToLastPosition",
            "world.zone",
            vec![ApiParamSpec::pos("position", ApiParamType::List, true, "Position 列表")],
            vec![ApiPortSpec::new(
                "out_distance",
                ApiParamType::Number,
                "指定位置到上次命中 Area 的距离",
            )],
            false,
            "计算指定 Position 列表到上一次 Inside() 命中 Area 的距离",
        ),
        obj_method(
            "zone_distance_to_nearest",
            "Zone",
            "DistanceToNearest",
            "world.zone",
            vec![],
            vec![ApiPortSpec::new(
                "out_distance",
                ApiParamType::Number,
                "玩家到 Zone 中最近 Area 的距离",
            )],
            false,
            "计算玩家到 Zone 内最近 Area 的距离",
        ),
        obj_method(
            "zone_distance_to_nearest_coords",
            "Zone",
            "DistanceToNearest",
            "world.zone",
            vec![
                ApiParamSpec::named("stage", "stage", ApiParamType::Enum, true, "场景名（stage=）")
                    .with_enum("stage_types"),
                ApiParamSpec::named("x", "x", ApiParamType::Number, true, "X（x=）"),
                ApiParamSpec::named("y", "y", ApiParamType::Number, true, "Y（y=）"),
                ApiParamSpec::named("z", "z", ApiParamType::Number, true, "Z（z=）"),
            ],
            vec![ApiPortSpec::new(
                "out_distance",
                ApiParamType::Number,
                "指定坐标到最近 Area 的距离",
            )],
            false,
            "计算指定坐标到 Zone 内最近 Area 的距离",
        ),
        obj_method(
            "zone_distance_to_nearest_pos",
            "Zone",
            "DistanceToNearest",
            "world.zone",
            vec![ApiParamSpec::pos("position", ApiParamType::List, true, "Position 列表")],
            vec![ApiPortSpec::new(
                "out_distance",
                ApiParamType::Number,
                "指定位置到最近 Area 的距离",
            )],
            false,
            "计算指定 Position 列表到 Zone 内最近 Area 的距离",
        ),
    ]
}

fn condition_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_condition".to_string(),
            code_name: "CreateCondition".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "conditions".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "condition",
                    ApiParamType::String,
                    true,
                    "Condition 微型 DSL 表达式（如 \"[Exposed_Front,!Crouching]\"，位置参数）",
                ),
                ApiParamSpec::named(
                    "id",
                    "id",
                    ApiParamType::String,
                    false,
                    "可选子条件 ID（供在另外的条件表达式中以 Subcondition_ID 引用，id=）",
                ),
            ],
            outputs: vec![ApiPortSpec::object(
                "out_condition",
                "Condition",
                "预编译 Condition 对象",
            )],
            is_flow: true,
            description: "创建预编译条件检查对象（支持 [AND]、(OR)、!NOT 与 Subcondition）".to_string(),
        },
        obj_method(
            "condition_check",
            "Condition",
            "Check",
            "conditions",
            vec![],
            vec![ApiPortSpec::new(
                "out_result",
                ApiParamType::Boolean,
                "当前条件是否满足",
            )],
            false,
            "检查预编译 Condition 是否满足",
        ),
    ]
}

fn item_condition_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_item_condition_zone".to_string(),
            code_name: "CreateItemCondition".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "conditions".to_string(),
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
                    "zone",
                    "zone",
                    ApiParamType::Object,
                    true,
                    "目标 Zone 对象（zone=）",
                )
                .with_object_type("Zone"),
                ApiParamSpec::named("id", "id", ApiParamType::String, false, "可选子条件 ID（id=）"),
            ],
            outputs: vec![ApiPortSpec::object(
                "out_condition",
                "ItemCondition",
                "物品区域条件对象",
            )],
            is_flow: true,
            description: "创建检测指定掉落物是否位于 Zone 内的条件对象".to_string(),
        },
        ApiEntry {
            id: "create_item_condition_area".to_string(),
            code_name: "CreateItemCondition".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "conditions".to_string(),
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
                    "area",
                    "area",
                    ApiParamType::Object,
                    true,
                    "目标 Area 对象（area=）",
                )
                .with_object_type("Area"),
                ApiParamSpec::named("id", "id", ApiParamType::String, false, "可选子条件 ID（id=）"),
            ],
            outputs: vec![ApiPortSpec::object(
                "out_condition",
                "ItemCondition",
                "物品区域条件对象",
            )],
            is_flow: true,
            description: "创建检测指定掉落物是否位于 Area 内的条件对象".to_string(),
        },
        obj_method(
            "item_condition_check",
            "ItemCondition",
            "Check",
            "conditions",
            vec![],
            vec![ApiPortSpec::new(
                "out_result",
                ApiParamType::Boolean,
                "掉落物是否处于目标区域内",
            )],
            false,
            "检查物品是否位于指定 Area/Zone 内",
        ),
    ]
}

fn interact_area_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_interact_area".to_string(),
            code_name: "CreateInteractArea".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "world.interact".to_string(),
            params: vec![
                ApiParamSpec::named("stage", "stage", ApiParamType::Enum, true, "场景名（stage=）")
                    .with_enum("stage_types"),
                ApiParamSpec::named("x", "x", ApiParamType::Number, true, "中心 X（x=）"),
                ApiParamSpec::named("y", "y", ApiParamType::Number, true, "中心 Y（y=）"),
                ApiParamSpec::named("z", "z", ApiParamType::Number, true, "中心 Z（z=）"),
                ApiParamSpec::named("r", "r", ApiParamType::Number, true, "交互半径（r=）"),
                ApiParamSpec::named("text", "text", ApiParamType::String, true, "提示文本（text=）"),
                ApiParamSpec::named(
                    "options",
                    "options",
                    ApiParamType::List,
                    false,
                    "可选多选菜单文本 0 基 List（options=）",
                ),
            ],
            outputs: vec![ApiPortSpec::object(
                "out_interact_area",
                "InteractArea",
                "交互区域对象",
            )],
            is_flow: true,
            description: "创建玩家靠近后可按交互键（或选择选项）的交互区域".to_string(),
        },
        obj_method(
            "interact_area_check",
            "InteractArea",
            "Check",
            "world.interact",
            vec![],
            vec![ApiPortSpec::new(
                "out_result",
                ApiParamType::Any,
                "无 options 返回 Boolean；有 options 返回选中索引 Number 或 null",
            )],
            false,
            "检查本帧玩家是否触发了该交互区域",
        ),
    ]
}

fn text_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_text".to_string(),
            code_name: "CreateText".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "ui.text".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::object(
                "out_text",
                "Text",
                "屏幕字幕/文本显示队列对象",
            )],
            is_flow: true,
            description: "创建一个屏幕文本显示队列对象".to_string(),
        },
        obj_method(
            "text_set_face",
            "Text",
            "SetFace",
            "ui.text",
            vec![
                ApiParamSpec::named("color", "color", ApiParamType::Color, false, "字体主色（color=）"),
                ApiParamSpec::named("dilate", "dilate", ApiParamType::Number, false, "字体边缘扩张（dilate=）"),
            ],
            vec![],
            true,
            "设置文本字体表面颜色与膨胀度",
        ),
        obj_method(
            "text_set_outline",
            "Text",
            "SetOutline",
            "ui.text",
            vec![
                ApiParamSpec::named("color", "color", ApiParamType::Color, false, "描边颜色（color=）"),
                ApiParamSpec::named("width", "width", ApiParamType::Number, false, "描边宽度（width=）"),
            ],
            vec![],
            true,
            "设置文本描边颜色与宽度",
        ),
        obj_method(
            "text_set_underlay",
            "Text",
            "SetUnderlay",
            "ui.text",
            vec![
                ApiParamSpec::named("color", "color", ApiParamType::Color, false, "阴影颜色（color=）"),
                ApiParamSpec::named("dilate", "dilate", ApiParamType::Number, false, "阴影膨胀（dilate=）"),
                ApiParamSpec::named("softness", "softness", ApiParamType::Number, false, "阴影柔和度（softness=）"),
                ApiParamSpec::named("offsetx", "offsetx", ApiParamType::Number, false, "X 偏移（offsetx=）"),
                ApiParamSpec::named("offsety", "offsety", ApiParamType::Number, false, "Y 偏移（offsety=）"),
            ],
            vec![],
            true,
            "设置文本底衬/阴影样式",
        ),
        obj_method(
            "text_set_anchor",
            "Text",
            "SetAnchor",
            "ui.text",
            vec![
                ApiParamSpec::pos("anchor_x", ApiParamType::Number, true, "锚点 X (0..1，左下为原点)"),
                ApiParamSpec::pos("anchor_y", ApiParamType::Number, true, "锚点 Y (0..1，左下为原点)"),
            ],
            vec![],
            true,
            "设置文本默认屏幕锚点位置",
        ),
        obj_method(
            "text_set_alignment",
            "Text",
            "SetAlignment",
            "ui.text",
            vec![ApiParamSpec::pos(
                "alignment",
                ApiParamType::Enum,
                true,
                "对齐方式（TopLeft/Top/TopRight/Right/BottomRight/Bottom/BottomLeft/Left/Center）",
            )
            .with_enum("text_alignments")],
            vec![],
            true,
            "设置文本默认对齐方式",
        ),
        obj_method(
            "text_set_size",
            "Text",
            "SetSize",
            "ui.text",
            vec![ApiParamSpec::pos("size", ApiParamType::Number, true, "字体大小")],
            vec![],
            true,
            "设置文本默认字号",
        ),
        obj_method(
            "text_set_width",
            "Text",
            "SetWidth",
            "ui.text",
            vec![ApiParamSpec::pos("width", ApiParamType::Number, true, "文本框宽度")],
            vec![],
            true,
            "设置文本默认换行宽度",
        ),
        obj_method(
            "text_set_front_layer",
            "Text",
            "SetFrontLayer",
            "ui.text",
            vec![ApiParamSpec::pos(
                "in_frontlayer",
                ApiParamType::Boolean,
                true,
                "是否渲染在黑屏遮罩之上",
            )],
            vec![],
            true,
            "设置文本是否显示在前景层（黑屏之上可见）",
        ),
        obj_method(
            "text_clear",
            "Text",
            "Clear",
            "ui.text",
            vec![],
            vec![],
            true,
            "清空文本显示队列",
        ),
        obj_method(
            "text_add",
            "Text",
            "Add",
            "ui.text",
            vec![
                ApiParamSpec::named("text", "text", ApiParamType::String, false, "文本内容（text=）"),
                ApiParamSpec::named("delay", "delay", ApiParamType::Number, false, "延迟秒数（delay=）"),
                ApiParamSpec::named("fadein", "fadein", ApiParamType::Number, false, "淡入秒数（fadein=）"),
                ApiParamSpec::named("fadeout", "fadeout", ApiParamType::Number, false, "淡出秒数（fadeout=）"),
                ApiParamSpec::named(
                    "duration",
                    "duration",
                    ApiParamType::Number,
                    false,
                    "持续秒数（<0 永久显示直到 Clear，duration=）",
                ),
                ApiParamSpec::named("facecolor", "facecolor", ApiParamType::Color, false, "字体颜色（facecolor=）"),
                ApiParamSpec::named("facedilate", "facedilate", ApiParamType::Number, false, "字体膨胀（facedilate=）"),
                ApiParamSpec::named("outlinecolor", "outlinecolor", ApiParamType::Color, false, "描边颜色（outlinecolor=）"),
                ApiParamSpec::named("outlinewidth", "outlinewidth", ApiParamType::Number, false, "描边宽度（outlinewidth=）"),
                ApiParamSpec::named("underlaycolor", "underlaycolor", ApiParamType::Color, false, "阴影颜色（underlaycolor=）"),
                ApiParamSpec::named("underlaydilate", "underlaydilate", ApiParamType::Number, false, "阴影膨胀（underlaydilate=）"),
                ApiParamSpec::named("underlaysoftness", "underlaysoftness", ApiParamType::Number, false, "阴影柔和度（underlaysoftness=）"),
                ApiParamSpec::named("underlayoffsetx", "underlayoffsetx", ApiParamType::Number, false, "阴影 X 偏移（underlayoffsetx=）"),
                ApiParamSpec::named("underlayoffsety", "underlayoffsety", ApiParamType::Number, false, "阴影 Y 偏移（underlayoffsety=）"),
                ApiParamSpec::named("size", "size", ApiParamType::Number, false, "字号（size=）"),
                ApiParamSpec::named("alignment", "alignment", ApiParamType::Enum, false, "对齐方式（alignment=）")
                    .with_enum("text_alignments"),
                ApiParamSpec::named("anchorx", "anchorx", ApiParamType::Number, false, "锚点 X（anchorx=）"),
                ApiParamSpec::named("anchory", "anchory", ApiParamType::Number, false, "锚点 Y（anchory=）"),
                ApiParamSpec::named("width", "width", ApiParamType::Number, false, "文本宽度（width=）"),
                ApiParamSpec::pos(
                    "params_list",
                    ApiParamType::List,
                    false,
                    "可选覆盖参数 List（位置参数，优先级高于命名参数）",
                ),
            ],
            vec![],
            true,
            "向文本队列添加一条带淡入淡出和样式覆盖的字幕文本",
        ),
    ]
}

fn messenger_chat_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_messenger_chat_text".to_string(),
            code_name: "CreateMessengerChat".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "ui.messenger".to_string(),
            params: vec![
                ApiParamSpec::pos("title", ApiParamType::String, true, "聊天窗口标题（位置参数）"),
                ApiParamSpec::named(
                    "icontext",
                    "icontext",
                    ApiParamType::String,
                    false,
                    "图标文字（icontext=）",
                ),
                ApiParamSpec::named(
                    "icontextcolor",
                    "icontextcolor",
                    ApiParamType::Color,
                    false,
                    "图标文字颜色（icontextcolor=）",
                ),
                ApiParamSpec::named(
                    "iconcolor",
                    "iconcolor",
                    ApiParamType::Color,
                    false,
                    "图标背景颜色（iconcolor=）",
                ),
            ],
            outputs: vec![ApiPortSpec::object(
                "out_chat",
                "MessengerChat",
                "MessengerChat 手机聊天窗口对象",
            )],
            is_flow: true,
            description: "创建带文字头像图标的手机聊天窗口".to_string(),
        },
        ApiEntry {
            id: "create_messenger_chat_icon".to_string(),
            code_name: "CreateMessengerChat".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "ui.messenger".to_string(),
            params: vec![
                ApiParamSpec::pos("title", ApiParamType::String, true, "聊天窗口标题（位置参数）"),
                ApiParamSpec::named(
                    "iconfilename",
                    "iconfilename",
                    ApiParamType::String,
                    false,
                    "自定义图片文件名或路径（iconfilename=）",
                ),
                ApiParamSpec::named(
                    "iconcolor",
                    "iconcolor",
                    ApiParamType::Color,
                    false,
                    "图标边框颜色（iconcolor=）",
                ),
            ],
            outputs: vec![ApiPortSpec::object(
                "out_chat",
                "MessengerChat",
                "MessengerChat 手机聊天窗口对象",
            )],
            is_flow: true,
            description: "创建带自定义图片头像的手机聊天窗口".to_string(),
        },
        obj_method(
            "messenger_add",
            "MessengerChat",
            "Add",
            "ui.messenger",
            vec![
                ApiParamSpec::pos(
                    "text",
                    ApiParamType::String,
                    true,
                    "消息文本或图片引用（位置参数）",
                ),
                ApiParamSpec::pos(
                    "orientation",
                    ApiParamType::Enum,
                    true,
                    "消息方向：Left / Right（位置参数）",
                )
                .with_enum("chat_orientations"),
                ApiParamSpec::named("user", "user", ApiParamType::String, false, "发送者昵称（user=）"),
                ApiParamSpec::named(
                    "usercolor",
                    "usercolor",
                    ApiParamType::Color,
                    false,
                    "发送者昵称颜色（usercolor=）",
                ),
                ApiParamSpec::named(
                    "silent",
                    "silent",
                    ApiParamType::Boolean,
                    false,
                    "是否静默添加不弹窗提醒（silent=）",
                )
                .with_default(ApiDefaultValue::Bool(false))
                .omit_if_default(),
            ],
            vec![],
            true,
            "向聊天窗口追加一条文本或图片消息",
        ),
        obj_method(
            "messenger_clear",
            "MessengerChat",
            "Clear",
            "ui.messenger",
            vec![],
            vec![],
            true,
            "清空当前聊天窗口的历史消息",
        ),
        obj_method(
            "messenger_set_buttons_clear",
            "MessengerChat",
            "SetButtons",
            "ui.messenger",
            vec![],
            vec![],
            true,
            "无参调用清空聊天窗口底部的所有回复按钮",
        ),
        obj_method(
            "messenger_set_buttons",
            "MessengerChat",
            "SetButtons",
            "ui.messenger",
            vec![
                ApiParamSpec::pos("caption1", ApiParamType::String, true, "第一个按钮文本"),
                ApiParamSpec::variadic("more_captions", ApiParamType::String, "更多按钮文本（变长位置参数）"),
                ApiParamSpec::named(
                    "ids",
                    "ids",
                    ApiParamType::List,
                    false,
                    "可选按钮返回值列表（ids=）",
                ),
            ],
            vec![],
            true,
            "设置聊天窗口底部的可选回复按钮（变长位置参数）",
        ),
        obj_method(
            "messenger_set_buttons_list",
            "MessengerChat",
            "SetButtons",
            "ui.messenger",
            vec![
                ApiParamSpec::pos("captions", ApiParamType::List, true, "按钮文本列表（位置参数）"),
                ApiParamSpec::named(
                    "ids",
                    "ids",
                    ApiParamType::List,
                    false,
                    "可选按钮返回值列表（ids=）",
                ),
            ],
            vec![],
            true,
            "通过字符串列表设置聊天窗口底部回复按钮",
        ),
        obj_method(
            "messenger_clicked",
            "MessengerChat",
            "Clicked",
            "ui.messenger",
            vec![],
            vec![ApiPortSpec::new(
                "out_clicked",
                ApiParamType::Any,
                "上一帧未点击返回 null；设置了 ids= 返回对应值，否则返回 0 基索引",
            )],
            false,
            "查询玩家上一帧在聊天窗口点击的回复按钮",
        ),
        obj_method(
            "messenger_opened",
            "MessengerChat",
            "Opened",
            "ui.messenger",
            vec![],
            vec![ApiPortSpec::new(
                "out_opened",
                ApiParamType::Boolean,
                "当前聊天窗口是否打开可见",
            )],
            false,
            "检查玩家当前是否正打开该聊天窗口",
        ),
    ]
}

fn audio_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_audio".to_string(),
            code_name: "CreateAudio".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "game.audio".to_string(),
            params: vec![ApiParamSpec::pos(
                "file_path",
                ApiParamType::String,
                true,
                "项目相对音频路径（支持 .wav/.ogg/.mp3，位置参数）",
            )],
            outputs: vec![ApiPortSpec::object("out_audio", "Audio", "已加载的 Audio 对象")],
            is_flow: true,
            description: "从项目目录加载自定义音频文件".to_string(),
        },
        obj_method(
            "audio_play",
            "Audio",
            "Play",
            "game.audio",
            vec![
                ApiParamSpec::named("volume", "volume", ApiParamType::Number, false, "音量 (0..1，volume=)")
                    .with_default(ApiDefaultValue::Number(1.0))
                    .omit_if_default(),
                ApiParamSpec::named("x", "x", ApiParamType::Number, false, "3D 空间 X（x=）"),
                ApiParamSpec::named("y", "y", ApiParamType::Number, false, "3D 空间 Y（y=）"),
                ApiParamSpec::named("z", "z", ApiParamType::Number, false, "3D 空间 Z（z=）"),
            ],
            vec![ApiPortSpec::new(
                "out_instance_id",
                ApiParamType::Number,
                "播放实例 ID（可传给 StopAudio）",
            )],
            true,
            "播放音频（省略 x/y/z 为 2D 播放），返回实例 ID",
        ),
        obj_method(
            "audio_length",
            "Audio",
            "Length",
            "game.audio",
            vec![],
            vec![ApiPortSpec::new(
                "out_length",
                ApiParamType::Number,
                "音频总时长（秒）",
            )],
            false,
            "获取音频文件的播放时长（秒）",
        ),
    ]
}

fn gallery_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_gallery".to_string(),
            code_name: "CreateGallery".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "game.snapshot".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "callback_function",
                    ApiParamType::String,
                    false,
                    "可选过滤回调标签名（接收 data，设 _result=true 保留）",
                ),
                ApiParamSpec::pos("condition", ApiParamType::Object, false, "可选 Condition 对象")
                    .with_object_type("Condition"),
                ApiParamSpec::pos("area", ApiParamType::Object, false, "可选 Area 对象")
                    .with_object_type("Area"),
                ApiParamSpec::pos("zone", ApiParamType::Object, false, "可选 Zone 对象")
                    .with_object_type("Zone"),
            ],
            outputs: vec![ApiPortSpec::object("out_gallery", "Gallery", "图库选择对象")],
            is_flow: true,
            description:
                "创建按条件/区域/回调筛选照片的图库对象（4 个可选位置参数由引擎按运行时类型识别，省略前置参数时不得补 null 占位）"
                    .to_string(),
        },
        obj_method(
            "gallery_show",
            "Gallery",
            "Show",
            "game.snapshot",
            vec![ApiParamSpec::named(
                "multiselect",
                "multiselect",
                ApiParamType::Boolean,
                false,
                "是否允许多选（默认 false，multiselect=）",
            )
            .with_default(ApiDefaultValue::Bool(false))
            .omit_if_default()],
            vec![],
            true,
            "弹出手机图库界面供玩家选择照片",
        ),
        obj_method(
            "gallery_confirmed",
            "Gallery",
            "Confirmed",
            "game.snapshot",
            vec![],
            vec![ApiPortSpec::new(
                "out_confirmed",
                ApiParamType::Boolean,
                "玩家是否已确认选择",
            )],
            false,
            "检查玩家是否已在图库界面点击确认",
        ),
        obj_method(
            "gallery_get_selection",
            "Gallery",
            "GetSelection",
            "game.snapshot",
            vec![],
            vec![ApiPortSpec::typed_object(
                "out_selection",
                ApiParamType::List,
                "List",
                "所选照片引用字符串的 0 基 List",
            )],
            false,
            "获取玩家在图库中所选照片的引用列表",
        ),
    ]
}

fn snapshot_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_snapshot".to_string(),
            code_name: "CreateSnapshot".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "game.snapshot".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "position",
                    "position",
                    ApiParamType::Vector,
                    true,
                    "相机位置向量（position=）",
                ),
                ApiParamSpec::named(
                    "direction",
                    "direction",
                    ApiParamType::Vector,
                    true,
                    "朝向欧拉角/方向向量（direction=）",
                ),
                ApiParamSpec::named("width", "width", ApiParamType::Number, false, "宽度像素（width=）"),
                ApiParamSpec::named("height", "height", ApiParamType::Number, false, "高度像素（height=）"),
                ApiParamSpec::named("fov", "fov", ApiParamType::Number, false, "视场角（fov=）"),
            ],
            outputs: vec![ApiPortSpec::object(
                "out_snapshot",
                "Snapshot",
                "快照相机对象（须等待下一帧渲染后再 Save，用完置 null 释放）",
            )],
            is_flow: true,
            description: "在指定视角创建快照相机对象（须下一帧才能 Save）".to_string(),
        },
        obj_method(
            "snapshot_save",
            "Snapshot",
            "Save",
            "game.snapshot",
            vec![ApiParamSpec::named(
                "hidden",
                "hidden",
                ApiParamType::Boolean,
                false,
                "是否隐藏不显示于普通图库（hidden=）",
            )
            .with_default(ApiDefaultValue::Bool(false))
            .omit_if_default()],
            vec![ApiPortSpec::new(
                "out_reference",
                ApiParamType::String,
                "保存后的图片引用字符串",
            )],
            true,
            "将快照相机画面保存为图片并返回图片引用字符串",
        ),
    ]
}

fn npc_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_npc_custom".to_string(),
            code_name: "CreateNPC".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "world.npc".to_string(),
            params: vec![
                ApiParamSpec::pos("avatar_type", ApiParamType::Enum, true, "NPC 外观大类（位置参数）")
                    .with_enum("npc_avatar_types"),
                ApiParamSpec::named(
                    "position",
                    "position",
                    ApiParamType::Vector,
                    true,
                    "生成位置 Vector（position=）",
                ),
                ApiParamSpec::named(
                    "rotation",
                    "rotation",
                    ApiParamType::Quaternion,
                    true,
                    "生成朝向 Quaternion（rotation=）",
                ),
                ApiParamSpec::named("body", "body", ApiParamType::Number, false, "体型编号（body=）"),
                ApiParamSpec::named("hair", "hair", ApiParamType::Number, false, "发型编号（hair=）"),
                ApiParamSpec::named("face", "face", ApiParamType::Number, false, "脸型编号（face=）"),
                ApiParamSpec::named("size", "size", ApiParamType::Number, false, "身高缩放（size=）"),
            ],
            outputs: vec![ApiPortSpec::object("out_npc", "NPC", "新生成的自定义 NPC 对象")],
            is_flow: true,
            description: "在场景中生成一个新的自定义 NPC".to_string(),
        },
        ApiEntry {
            id: "create_npc_existing".to_string(),
            code_name: "CreateNPC".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "world.npc".to_string(),
            params: vec![ApiParamSpec::pos(
                "id",
                ApiParamType::Number,
                true,
                "已存在原生 NPC 的数字 ID（如 _state.FoundNPC 或 _state.NPCs[i].ID）",
            )],
            outputs: vec![ApiPortSpec::object("out_npc", "NPC", "绑定到的 NPC 对象")],
            is_flow: true,
            description: "按数字 ID 获取场景中已存在的 NPC 对象引用".to_string(),
        },
        obj_method(
            "npc_is_alive",
            "NPC",
            "IsAlive",
            "world.npc",
            vec![],
            vec![ApiPortSpec::new("out_alive", ApiParamType::Boolean, "NPC 是否仍存活")],
            false,
            "检查 NPC 是否依然存在于场景中",
        ),
        obj_method(
            "npc_respawn",
            "NPC",
            "Respawn",
            "world.npc",
            vec![
                ApiParamSpec::named("position", "position", ApiParamType::Vector, false, "可选新位置（position=）"),
                ApiParamSpec::named("rotation", "rotation", ApiParamType::Quaternion, false, "可选新朝向（rotation=）"),
            ],
            vec![],
            true,
            "按原外观重生 NPC（ID 会发生变化）",
        ),
        obj_method(
            "npc_warp",
            "NPC",
            "Warp",
            "world.npc",
            vec![
                ApiParamSpec::named("position", "position", ApiParamType::Vector, false, "目标位置（position=）"),
                ApiParamSpec::named("rotation", "rotation", ApiParamType::Quaternion, false, "目标朝向（rotation=）"),
            ],
            vec![],
            true,
            "瞬移 NPC 到指定位置/朝向",
        ),
        obj_method(
            "npc_add_waypoint",
            "NPC",
            "AddWaypoint",
            "world.npc",
            vec![
                ApiParamSpec::pos("position", ApiParamType::Vector, true, "目标坐标 Vector（位置参数）"),
                ApiParamSpec::pos("rotation", ApiParamType::Quaternion, false, "可选到达后朝向（位置参数）"),
                ApiParamSpec::named("last", "last", ApiParamType::Boolean, false, "到达后是否自动淡出消失（last=）")
                    .with_default(ApiDefaultValue::Bool(false))
                    .omit_if_default(),
            ],
            vec![],
            true,
            "向 NPC 导航队列追加一个坐标路点",
        ),
        obj_method(
            "npc_add_waypoint_index",
            "NPC",
            "AddWaypoint",
            "world.npc",
            vec![
                ApiParamSpec::pos(
                    "waypoint_index",
                    ApiParamType::Number,
                    true,
                    "GetAllWaypoints() 中的内置交互路点索引（位置参数）",
                ),
                ApiParamSpec::named("last", "last", ApiParamType::Boolean, false, "到达后是否自动消失（last=）")
                    .with_default(ApiDefaultValue::Bool(false))
                    .omit_if_default(),
            ],
            vec![],
            true,
            "向 NPC 导航队列追加一个场景内置交互路点索引",
        ),
        obj_method(
            "npc_clear_waypoints",
            "NPC",
            "ClearWaypoints",
            "world.npc",
            vec![],
            vec![],
            true,
            "清空 NPC 所有路点并停止行走",
        ),
        rw_prop("npc_stopped", "NPC", "Stopped", "world.npc", "new_stopped", ApiParamType::Boolean, "读/写 NPC 是否暂停沿着路点行走"),
        obj_method(
            "npc_finished",
            "NPC",
            "Finished",
            "world.npc",
            vec![],
            vec![ApiPortSpec::new("out_finished", ApiParamType::Boolean, "是否走完全部路点（死亡返回 null）")],
            false,
            "检查 NPC 是否已走完所有路点",
        ),
        obj_method(
            "npc_get_id",
            "NPC",
            "GetID",
            "world.npc",
            vec![],
            vec![ApiPortSpec::new("out_id", ApiParamType::Number, "NPC 当前数字 ID")],
            false,
            "获取 NPC 数字 ID（重生后会变更）",
        ),
        obj_method(
            "npc_get_type",
            "NPC",
            "GetType",
            "world.npc",
            vec![],
            vec![ApiPortSpec::new("out_type", ApiParamType::String, "NPC 外观类型")],
            false,
            "获取 NPC 的 AvatarType 字符串",
        ),
        rw_prop("npc_strangeness", "NPC", "Strangeness", "world.npc", "new_strangeness", ApiParamType::Number, "读/写 NPC 警戒度数值"),
        rw_prop("npc_skip_strangeness", "NPC", "SkipStrangeness", "world.npc", "new_skip", ApiParamType::Boolean, "读/写 NPC 是否忽略玩家暴露"),
        rw_prop("npc_smartphone", "NPC", "Smartphone", "world.npc", "new_smartphone", ApiParamType::Boolean, "读/写 NPC 是否手持智能手机"),
        rw_prop("npc_headset", "NPC", "Headset", "world.npc", "new_headset", ApiParamType::Boolean, "读/写 NPC 是否佩戴耳机（NewOba/NewOji 无效）"),
        rw_prop("npc_glasses", "NPC", "Glasses", "world.npc", "new_glasses", ApiParamType::Boolean, "读/写 NPC 是否佩戴眼镜（仅 NewFemale/NewMale 支持）"),
        rw_prop("npc_size", "NPC", "Size", "world.npc", "new_size", ApiParamType::Number, "读/写 NPC 体型缩放"),
        rw_prop("npc_speed", "NPC", "Speed", "world.npc", "new_walking_speed", ApiParamType::Number, "读/写 NPC 行走速度"),
        rw_prop("npc_penis", "NPC", "Penis", "world.npc", "penis_state", ApiParamType::Number, "读/写男性器官状态（0=隐藏, 1=疲软, 2=勃起）"),
        rw_prop("npc_penis_scale", "NPC", "PenisScale", "world.npc", "scale", ApiParamType::Number, "读/写男性器官缩放"),
        obj_method(
            "npc_sees_player",
            "NPC",
            "SeesPlayer",
            "world.npc",
            vec![],
            vec![ApiPortSpec::new("out_sees", ApiParamType::Boolean, "是否看见玩家（死亡返回 null）")],
            false,
            "检查 NPC 是否看见玩家",
        ),
        obj_method(
            "npc_sees_flashing",
            "NPC",
            "SeesFlashing",
            "world.npc",
            vec![],
            vec![ApiPortSpec::new("out_sees", ApiParamType::Boolean, "是否看见玩家暴露（死亡返回 null）")],
            false,
            "检查 NPC 是否看见玩家暴露身体",
        ),
        obj_method(
            "npc_get_position",
            "NPC",
            "GetPosition",
            "world.npc",
            vec![],
            vec![ApiPortSpec::typed_object(
                "out_position",
                ApiParamType::List,
                "List",
                "NPC 位置 List（含 stage/x/y/z/rx/ry/rz/rw，死亡返回 null）",
            )],
            false,
            "获取 NPC 当前场景与坐标位置",
        ),
        obj_method(
            "npc_get_state",
            "NPC",
            "GetState",
            "world.npc",
            vec![],
            vec![ApiPortSpec::new("out_state", ApiParamType::String, "NPC 当前 AI 状态字符串")],
            false,
            "获取 NPC 当前 AI 状态",
        ),
        obj_method(
            "npc_activate_sex",
            "NPC",
            "ActivateSex",
            "world.npc",
            vec![],
            vec![],
            true,
            "触发与该 NPC 的性爱互动（可配合 SetSexPosition / DeactivateSex）",
        ),
        rw_prop("npc_trace_player", "NPC", "TracePlayer", "world.npc", "value", ApiParamType::Boolean, "读/写 NPC 是否主动追踪玩家"),
        rw_prop("npc_can_game_over", "NPC", "CanGameOver", "world.npc", "value", ApiParamType::Boolean, "读/写被该 NPC 发现时是否允许触发 GameOver"),
        obj_method(
            "npc_play_action",
            "NPC",
            "PlayAction",
            "world.npc",
            vec![ApiParamSpec::pos(
                "action_name",
                ApiParamType::Enum,
                false,
                "NPC 动作动画名（位置参数；传 NoAction/None 取消）",
            )
            .with_enum("npc_actions")],
            vec![],
            true,
            "让 NPC 播放指定交互/表情动画",
        ),
    ]
}

fn input_entries() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "create_input".to_string(),
            code_name: "CreateInput".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "input".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "button",
                    ApiParamType::String,
                    true,
                    "按键路径（Unity InputSystem 语法，如 \"<Keyboard>/e\"，位置参数）",
                ),
                ApiParamSpec::named(
                    "modifier",
                    "modifier",
                    ApiParamType::String,
                    false,
                    "可选单个修饰键（modifier=）",
                ),
                ApiParamSpec::named(
                    "interaction",
                    "interaction",
                    ApiParamType::String,
                    false,
                    "可选交互判定表达式（如 \"hold(duration=0.4)\"，interaction=）",
                ),
            ],
            outputs: vec![ApiPortSpec::object("out_input", "Input", "输入监听对象")],
            is_flow: true,
            description: "创建单修饰键键盘/鼠标输入监听对象".to_string(),
        },
        ApiEntry {
            id: "create_input_multi".to_string(),
            code_name: "CreateInput".to_string(),
            entry_kind: ApiEntryKind::Constructor,
            scene_category: "input".to_string(),
            params: vec![
                ApiParamSpec::pos("button", ApiParamType::String, true, "主按键路径（位置参数）"),
                ApiParamSpec::named(
                    "modifier1",
                    "modifier1",
                    ApiParamType::String,
                    true,
                    "第一个修饰键（modifier1=）",
                ),
                ApiParamSpec::named(
                    "modifier2",
                    "modifier2",
                    ApiParamType::String,
                    true,
                    "第二个修饰键（modifier2=）",
                ),
                ApiParamSpec::named(
                    "interaction",
                    "interaction",
                    ApiParamType::String,
                    false,
                    "可选交互判定表达式（interaction=）",
                ),
            ],
            outputs: vec![ApiPortSpec::object("out_input", "Input", "双修饰键输入监听对象")],
            is_flow: true,
            description: "创建带两个修饰键的输入监听对象".to_string(),
        },
        obj_method(
            "input_was_pressed",
            "Input",
            "WasPressed",
            "input",
            vec![],
            vec![ApiPortSpec::new("out_pressed", ApiParamType::Boolean, "本帧是否刚按下")],
            false,
            "检查本帧是否刚按下按键（需松开后才能再次触发）",
        ),
        obj_method(
            "input_was_released",
            "Input",
            "WasReleased",
            "input",
            vec![],
            vec![ApiPortSpec::new("out_released", ApiParamType::Boolean, "本帧是否刚松开")],
            false,
            "检查本帧是否刚松开按键",
        ),
        obj_method(
            "input_was_performed",
            "Input",
            "WasPerformed",
            "input",
            vec![],
            vec![ApiPortSpec::new(
                "out_performed",
                ApiParamType::Boolean,
                "是否满足 interaction 触发条件",
            )],
            false,
            "检查本帧是否满足 interaction 条件（如长按完成）",
        ),
        obj_method(
            "input_is_pressed",
            "Input",
            "IsPressed",
            "input",
            vec![],
            vec![ApiPortSpec::new(
                "out_is_pressed",
                ApiParamType::Boolean,
                "当前是否处于按住状态",
            )],
            false,
            "只要按键及全部修饰键保持按住，每帧均返回 true",
        ),
    ]
}
