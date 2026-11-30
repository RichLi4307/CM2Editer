//! 官方内置全局变量、通用函数、数学/向量函数、字符串与文件函数声明

use super::types::{ApiDefaultValue, ApiEntry, ApiEntryKind, ApiParamSpec, ApiParamType, ApiPortSpec};

/// 返回全部全局变量与通用/数学/向量/字符串/文件官方 API 条目
pub(crate) fn entries() -> Vec<ApiEntry> {
    let mut list = Vec::new();
    list.extend(global_states());
    list.extend(general_functions());
    list.extend(math_functions());
    list.extend(vector_functions());
    list.extend(string_functions());
    list.extend(file_functions());
    list
}

fn global_states() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "global_state".to_string(),
            code_name: "_state".to_string(),
            entry_kind: ApiEntryKind::GlobalState,
            scene_category: "globals".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::typed_object(
                "out_value",
                ApiParamType::List,
                "List",
                "只读玩家状态快照 List（每帧前自动更新）",
            )],
            is_flow: false,
            description: "只读玩家状态快照列表，包含 Position、Cosplay、AdultToys、NPCs 等字段".to_string(),
        },
        ApiEntry {
            id: "global_stagechanged".to_string(),
            code_name: "_stagechanged".to_string(),
            entry_kind: ApiEntryKind::GlobalState,
            scene_category: "globals".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::new(
                "out_value",
                ApiParamType::Boolean,
                "本帧与上一帧之间场景是否发生切换",
            )],
            is_flow: false,
            description: "布尔内置全局变量，当玩家在本帧切换场景时为 true".to_string(),
        },
        ApiEntry {
            id: "global_timediff".to_string(),
            code_name: "_timediff".to_string(),
            entry_kind: ApiEntryKind::GlobalState,
            scene_category: "globals".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::new(
                "out_value",
                ApiParamType::Number,
                "上一帧到本帧的游戏内时间差（秒，已计入减速与暂停）",
            )],
            is_flow: false,
            description: "每帧时间增量（秒），Listener 计时的标准累加量".to_string(),
        },
        ApiEntry {
            id: "global_time".to_string(),
            code_name: "_time".to_string(),
            entry_kind: ApiEntryKind::GlobalState,
            scene_category: "globals".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::new(
                "out_value",
                ApiParamType::Number,
                "累计游戏内时间（秒，已计入减速与暂停）",
            )],
            is_flow: false,
            description: "游戏内累计经过的时间（秒）".to_string(),
        },
        ApiEntry {
            id: "global_save".to_string(),
            code_name: "_save".to_string(),
            entry_kind: ApiEntryKind::GlobalState,
            scene_category: "globals".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::typed_object(
                "out_value",
                ApiParamType::List,
                "List",
                "随游戏存档持久化的 List（不可存放非 List 对象）",
            )],
            is_flow: false,
            description: "随存档文件保存和加载的持久化数据列表".to_string(),
        },
        ApiEntry {
            id: "global_settings".to_string(),
            code_name: "_settings".to_string(),
            entry_kind: ApiEntryKind::GlobalState,
            scene_category: "globals".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::typed_object(
                "out_value",
                ApiParamType::List,
                "List",
                "meta.json 设置菜单当前配置值列表",
            )],
            is_flow: false,
            description: "当前项目在游戏设置菜单中保存的设置值列表".to_string(),
        },
        ApiEntry {
            id: "global_mod".to_string(),
            code_name: "_mod".to_string(),
            entry_kind: ApiEntryKind::GlobalState,
            scene_category: "globals".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::typed_object(
                "out_value",
                ApiParamType::List,
                "List",
                "当前项目暴露给其他项目的共享 List",
            )],
            is_flow: false,
            description: "向其他 Mod 项目公开共享的列表（非 List 对象将被移除）".to_string(),
        },
        ApiEntry {
            id: "global_mods".to_string(),
            code_name: "_mods".to_string(),
            entry_kind: ApiEntryKind::GlobalState,
            scene_category: "globals".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::typed_object(
                "out_value",
                ApiParamType::List,
                "List",
                "所有已激活项目的列表（数字索引为项目名，项目名索引为对应 _mod）",
            )],
            is_flow: false,
            description: "包含全部已激活 Mod 项目名及其 _mod 共享表的全局列表".to_string(),
        },
        ApiEntry {
            id: "global_name".to_string(),
            code_name: "_name".to_string(),
            entry_kind: ApiEntryKind::GlobalState,
            scene_category: "globals".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::new(
                "out_value",
                ApiParamType::String,
                "当前 Mod 项目自身名称（与 _mods 中的键一致）",
            )],
            is_flow: false,
            description: "当前 Mod 项目的文件夹名称字符串".to_string(),
        },
    ]
}

fn general_functions() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "log".to_string(),
            code_name: "Log".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![ApiParamSpec::pos(
                "output",
                ApiParamType::Any,
                false,
                "要打印到控制台的值（位置参数）",
            )],
            outputs: vec![],
            is_flow: true,
            description: "向游戏/BepInEx 控制台输出一条日志".to_string(),
        },
        ApiEntry {
            id: "warning".to_string(),
            code_name: "Warning".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![ApiParamSpec::pos(
                "output",
                ApiParamType::Any,
                false,
                "要打印的警告信息（位置参数）",
            )],
            outputs: vec![],
            is_flow: true,
            description: "向控制台输出一条警告日志".to_string(),
        },
        ApiEntry {
            id: "error".to_string(),
            code_name: "Error".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![ApiParamSpec::pos(
                "output",
                ApiParamType::Any,
                false,
                "要打印的错误信息（位置参数）",
            )],
            outputs: vec![],
            is_flow: true,
            description: "向控制台输出一条错误日志".to_string(),
        },
        ApiEntry {
            id: "global_var".to_string(),
            code_name: "Global".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "variables".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "variable_name",
                    ApiParamType::String,
                    true,
                    "全局变量名（位置参数）",
                ),
                ApiParamSpec::pos(
                    "value",
                    ApiParamType::Any,
                    false,
                    "可选新值；传入则写入并返回该值",
                ),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_value",
                ApiParamType::Any,
                "全局变量当前或更新后的值",
            )],
            is_flow: true,
            description: "穿透同名局部变量直接读取或创建/修改全局变量".to_string(),
        },
        ApiEntry {
            id: "local_var".to_string(),
            code_name: "Local".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "variables".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "variable_name",
                    ApiParamType::String,
                    true,
                    "局部变量名（位置参数）",
                ),
                ApiParamSpec::pos(
                    "value",
                    ApiParamType::Any,
                    false,
                    "可选初始值/新值",
                ),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_value",
                ApiParamType::Any,
                "当前作用域局部变量的当前或更新后值",
            )],
            is_flow: true,
            description: "在当前作用域强制创建或访问局部变量（遮蔽外层同名变量）".to_string(),
        },
        ApiEntry {
            id: "get_type".to_string(),
            code_name: "GetType".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![ApiParamSpec::pos(
                "value",
                ApiParamType::Any,
                true,
                "要检测类型的值",
            )],
            outputs: vec![ApiPortSpec::new(
                "out_type",
                ApiParamType::String,
                "类型名称字符串",
            )],
            is_flow: false,
            description: "返回给定值的运行时类型名称".to_string(),
        },
        ApiEntry {
            id: "get_mods".to_string(),
            code_name: "GetMods".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::typed_object(
                "out_mods",
                ApiParamType::List,
                "List",
                "已安装 BepInEx Mod 的 GUID 字符串列表",
            )],
            is_flow: false,
            description: "获取当前游戏内所有已安装 BepInEx Mod 的 GUID 列表".to_string(),
        },
        ApiEntry {
            id: "get_mod_version".to_string(),
            code_name: "GetModVersion".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![ApiParamSpec::pos(
                "mod_guid",
                ApiParamType::String,
                false,
                "可选 Mod GUID；省略时返回 Custom Mission 版本",
            )],
            outputs: vec![ApiPortSpec::typed_object(
                "out_version",
                ApiParamType::List,
                "List",
                "含 Major/Minor/Build 的版本 List，未安装时为 null",
            )],
            is_flow: false,
            description: "获取指定 Mod 或 Custom Missions 2 本身的版本列表".to_string(),
        },
        ApiEntry {
            id: "dump_variables".to_string(),
            code_name: "DumpVariables".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![ApiParamSpec::pos(
                "recursion_count",
                ApiParamType::Number,
                false,
                "可选递归打印 List 深度",
            )],
            outputs: vec![],
            is_flow: true,
            description: "将当前及所有父作用域中的变量打印到控制台".to_string(),
        },
        ApiEntry {
            id: "dump_variable".to_string(),
            code_name: "DumpVariable".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![
                ApiParamSpec::pos("variable", ApiParamType::Any, true, "要打印的变量"),
                ApiParamSpec::pos(
                    "recursion_count",
                    ApiParamType::Number,
                    false,
                    "可选递归深度",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "打印单个变量的值（常用于展开检查嵌套 List）".to_string(),
        },
        ApiEntry {
            id: "call_function".to_string(),
            code_name: "CallFunction".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "function_name",
                    ApiParamType::String,
                    true,
                    "要调用的函数/标签名称（位置参数）",
                ),
                ApiParamSpec::pos(
                    "parameters",
                    ApiParamType::List,
                    false,
                    "可选参数描述列表（位置参数）",
                ),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_result",
                ApiParamType::Any,
                "被调用函数的返回值",
            )],
            is_flow: true,
            description: "按函数名动态调用函数或标签（位置参数重载）".to_string(),
        },
        ApiEntry {
            id: "call_function_named".to_string(),
            code_name: "CallFunction".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "function",
                    "function",
                    ApiParamType::String,
                    true,
                    "要调用的函数/标签名称（function=）",
                ),
                ApiParamSpec::named(
                    "parameters",
                    "parameters",
                    ApiParamType::List,
                    false,
                    "可选参数描述列表（parameters=）",
                ),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_result",
                ApiParamType::Any,
                "被调用函数的返回值",
            )],
            is_flow: true,
            description: "按命名参数动态调用函数或标签".to_string(),
        },
        ApiEntry {
            id: "call_function_ref".to_string(),
            code_name: "CallFunction".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![ApiParamSpec::pos(
                "function_reference",
                ApiParamType::List,
                true,
                "含 function 与可选 parameters 的引用 List（位置参数）",
            )],
            outputs: vec![ApiPortSpec::new(
                "out_result",
                ApiParamType::Any,
                "被调用函数的返回值",
            )],
            is_flow: true,
            description: "按 FunctionReference 列表动态调用函数或标签".to_string(),
        },
        ApiEntry {
            id: "call_method".to_string(),
            code_name: "CallMethod".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "thread",
                    ApiParamType::Object,
                    true,
                    "目标线程或对象实例（位置参数）",
                )
                .with_object_type("Thread"),
                ApiParamSpec::pos(
                    "method_name",
                    ApiParamType::String,
                    true,
                    "方法或嵌套标签名称（位置参数）",
                ),
                ApiParamSpec::pos(
                    "parameters",
                    ApiParamType::List,
                    false,
                    "可选参数描述列表（位置参数）",
                ),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_result",
                ApiParamType::Any,
                "方法调用的返回值",
            )],
            is_flow: true,
            description: "动态调用线程对象的方法或嵌套子标签（位置参数重载）".to_string(),
        },
        ApiEntry {
            id: "call_method_named".to_string(),
            code_name: "CallMethod".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![
                ApiParamSpec::named(
                    "thread",
                    "thread",
                    ApiParamType::Object,
                    true,
                    "目标线程对象（thread=）",
                )
                .with_object_type("Thread"),
                ApiParamSpec::named(
                    "method",
                    "method",
                    ApiParamType::String,
                    true,
                    "方法或嵌套标签名（method=）",
                ),
                ApiParamSpec::named(
                    "parameters",
                    "parameters",
                    ApiParamType::List,
                    false,
                    "可选参数描述列表（parameters=）",
                ),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_result",
                ApiParamType::Any,
                "方法调用的返回值",
            )],
            is_flow: true,
            description: "按命名参数动态调用线程对象的方法或嵌套子标签".to_string(),
        },
        ApiEntry {
            id: "call_method_ref".to_string(),
            code_name: "CallMethod".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![ApiParamSpec::pos(
                "method_reference",
                ApiParamType::List,
                true,
                "含 thread、method 与可选 parameters 的引用 List（位置参数）",
            )],
            outputs: vec![ApiPortSpec::new(
                "out_result",
                ApiParamType::Any,
                "方法调用的返回值",
            )],
            is_flow: true,
            description: "按 MethodReference 列表动态调用线程对象的方法或嵌套子标签".to_string(),
        },
        ApiEntry {
            id: "function_exists".to_string(),
            code_name: "FunctionExists".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "conditions".to_string(),
            params: vec![ApiParamSpec::pos(
                "function_name",
                ApiParamType::String,
                true,
                "要检查的引擎/扩展函数名",
            )],
            outputs: vec![ApiPortSpec::new(
                "out_exists",
                ApiParamType::Boolean,
                "函数是否存在",
            )],
            is_flow: false,
            description: "检查引擎内置或 C# BepInEx 扩展函数是否存在（不适用于脚本自定义标签）".to_string(),
        },
        ApiEntry {
            id: "color".to_string(),
            code_name: "Color".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![
                ApiParamSpec::pos("red", ApiParamType::Number, true, "红色分量 (0..1)")
                    .with_default(ApiDefaultValue::Number(1.0)),
                ApiParamSpec::pos("green", ApiParamType::Number, true, "绿色分量 (0..1)")
                    .with_default(ApiDefaultValue::Number(1.0)),
                ApiParamSpec::pos("blue", ApiParamType::Number, true, "蓝色分量 (0..1)")
                    .with_default(ApiDefaultValue::Number(1.0)),
                ApiParamSpec::pos("alpha", ApiParamType::Number, false, "可选透明度分量 (0..1)")
                    .with_default(ApiDefaultValue::Number(1.0))
                    .omit_if_default(),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_color",
                ApiParamType::Color,
                "包含 r, g, b, a 的 Color 列表",
            )],
            is_flow: false,
            description: "构造颜色列表 Color(r, g, b[, a])".to_string(),
        },
        ApiEntry {
            id: "range_stop".to_string(),
            code_name: "Range".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![ApiParamSpec::pos(
                "stop",
                ApiParamType::Number,
                true,
                "结束整数（不包含）",
            )],
            outputs: vec![ApiPortSpec::typed_object(
                "out_list",
                ApiParamType::List,
                "List",
                "0..stop-1 的整数序列 List",
            )],
            is_flow: false,
            description: "生成从 0 到 stop-1 的整数序列列表".to_string(),
        },
        ApiEntry {
            id: "range_start_stop".to_string(),
            code_name: "Range".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "general".to_string(),
            params: vec![
                ApiParamSpec::pos("start", ApiParamType::Number, true, "起始整数（包含）")
                    .with_default(ApiDefaultValue::Number(0.0)),
                ApiParamSpec::pos("stop", ApiParamType::Number, true, "结束整数（不包含）"),
                ApiParamSpec::pos("step", ApiParamType::Number, false, "可选步长（默认 1）")
                    .with_default(ApiDefaultValue::Number(1.0))
                    .omit_if_default(),
            ],
            outputs: vec![ApiPortSpec::typed_object(
                "out_list",
                ApiParamType::List,
                "List",
                "start..stop 的整数序列 List",
            )],
            is_flow: false,
            description: "生成从 start 到 stop（可选步长 step）的整数序列列表".to_string(),
        },
        ApiEntry {
            id: "set_event".to_string(),
            code_name: "SetEvent".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "events".to_string(),
            params: vec![
                ApiParamSpec::pos("event_name", ApiParamType::String, true, "事件名称"),
                ApiParamSpec::pos(
                    "value",
                    ApiParamType::Any,
                    false,
                    "可选传递数据（支持 List，不支持非 List 的 Object）",
                ),
            ],
            outputs: vec![],
            is_flow: true,
            description: "触发跨项目事件：同步唤醒匹配的 EventListener，同时供下一帧 GetEvent 轮询".to_string(),
        },
        ApiEntry {
            id: "get_event".to_string(),
            code_name: "GetEvent".to_string(),
            entry_kind: ApiEntryKind::GlobalFunc,
            scene_category: "events".to_string(),
            params: vec![ApiParamSpec::pos(
                "event_name",
                ApiParamType::String,
                true,
                "要查询的事件名称",
            )],
            outputs: vec![ApiPortSpec::typed_object(
                "out_data",
                ApiParamType::List,
                "List",
                "包含上帧事件数据的 0 基 List；未触发返回 null",
            )],
            is_flow: false,
            description: "在下一帧轮询指定事件传递的数据列表".to_string(),
        },
    ]
}

fn math_functions() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "random".to_string(),
            code_name: "Random".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::new(
                "out_value",
                ApiParamType::Number,
                "[0, 1) 随机浮点数",
            )],
            is_flow: false,
            description: "返回 [0, 1) 区间内的随机浮点数".to_string(),
        },
        ApiEntry {
            id: "random_max".to_string(),
            code_name: "Random".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math".to_string(),
            params: vec![ApiParamSpec::pos(
                "max_exclusive",
                ApiParamType::Number,
                true,
                "随机上限（不包含）",
            )],
            outputs: vec![ApiPortSpec::new(
                "out_value",
                ApiParamType::Number,
                "[0, maxExclusive) 随机浮点数",
            )],
            is_flow: false,
            description: "返回 [0, maxExclusive) 区间内的随机浮点数".to_string(),
        },
        ApiEntry {
            id: "random_range".to_string(),
            code_name: "Random".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "min_inclusive",
                    ApiParamType::Number,
                    true,
                    "随机下限（包含）",
                ),
                ApiParamSpec::pos(
                    "max_exclusive",
                    ApiParamType::Number,
                    true,
                    "随机上限（不包含）",
                ),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_value",
                ApiParamType::Number,
                "[minInclusive, maxExclusive) 随机浮点数",
            )],
            is_flow: false,
            description: "返回 [minInclusive, maxExclusive) 区间内的随机浮点数".to_string(),
        },
        ApiEntry {
            id: "random_int".to_string(),
            code_name: "RandomInt".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math".to_string(),
            params: vec![],
            outputs: vec![ApiPortSpec::new(
                "out_value",
                ApiParamType::Number,
                "0 或 1 随机整数",
            )],
            is_flow: false,
            description: "随机返回 0 或 1".to_string(),
        },
        ApiEntry {
            id: "random_int_max".to_string(),
            code_name: "RandomInt".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math".to_string(),
            params: vec![ApiParamSpec::pos(
                "max_exclusive",
                ApiParamType::Number,
                true,
                "随机整数上限（不包含）",
            )],
            outputs: vec![ApiPortSpec::new(
                "out_value",
                ApiParamType::Number,
                "[0, maxExclusive) 随机整数",
            )],
            is_flow: false,
            description: "返回 [0, maxExclusive) 区间内的随机整数".to_string(),
        },
        ApiEntry {
            id: "random_int_range".to_string(),
            code_name: "RandomInt".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "min_inclusive",
                    ApiParamType::Number,
                    true,
                    "随机整数下限（包含）",
                ),
                ApiParamSpec::pos(
                    "max_exclusive",
                    ApiParamType::Number,
                    true,
                    "随机整数上限（不包含）",
                ),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_value",
                ApiParamType::Number,
                "[minInclusive, maxExclusive) 随机整数",
            )],
            is_flow: false,
            description: "返回 [minInclusive, maxExclusive) 区间内的随机整数".to_string(),
        },
        unary_math("sin", "Sin", "angle", "弧度角", "计算正弦值"),
        unary_math("cos", "Cos", "angle", "弧度角", "计算余弦值"),
        unary_math("tan", "Tan", "angle", "弧度角", "计算正切值"),
        unary_math("asin", "Asin", "value", "输入值 [-1, 1]", "计算反正弦值"),
        unary_math("acos", "Acos", "value", "输入值 [-1, 1]", "计算反余弦值"),
        unary_math("atan", "Atan", "value", "输入值", "计算反正切值"),
        unary_math("floor", "Floor", "value", "输入数值", "向下取整"),
        unary_math("ceil", "Ceil", "value", "输入数值", "向上取整"),
        unary_math("sign", "Sign", "value", "输入数值", "返回符号（-1 / 0 / 1）"),
        unary_math("abs", "Abs", "value", "输入数值", "计算绝对值"),
        unary_math("trunc", "Trunc", "value", "输入数值", "截断小数部分"),
        unary_math("round", "Round", "value", "输入数值", "四舍五入取整"),
        unary_math("log_n", "LogN", "value", "正实数", "计算自然对数 ln"),
        unary_math("log2", "Log2", "value", "正实数", "计算以 2 为底的对数"),
        unary_math("log10", "Log10", "value", "正实数", "计算以 10 为底的对数"),
        ApiEntry {
            id: "min".to_string(),
            code_name: "Min".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math".to_string(),
            params: vec![
                ApiParamSpec::pos("value1", ApiParamType::Number, true, "第一个比较值"),
                ApiParamSpec::variadic(
                    "more_values",
                    ApiParamType::Number,
                    "其余待比较数值（变长位置参数）",
                ),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_value",
                ApiParamType::Number,
                "所有输入中的最小值",
            )],
            is_flow: false,
            description: "返回任意个位置数值参数中的最小值".to_string(),
        },
        ApiEntry {
            id: "max".to_string(),
            code_name: "Max".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math".to_string(),
            params: vec![
                ApiParamSpec::pos("value1", ApiParamType::Number, true, "第一个比较值"),
                ApiParamSpec::variadic(
                    "more_values",
                    ApiParamType::Number,
                    "其余待比较数值（变长位置参数）",
                ),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_value",
                ApiParamType::Number,
                "所有输入中的最大值",
            )],
            is_flow: false,
            description: "返回任意个位置数值参数中的最大值".to_string(),
        },
    ]
}

fn unary_math(
    id: &str,
    code_name: &str,
    arg_name: &str,
    arg_desc: &str,
    desc: &str,
) -> ApiEntry {
    ApiEntry {
        id: id.to_string(),
        code_name: code_name.to_string(),
        entry_kind: ApiEntryKind::MathFunc,
        scene_category: "math".to_string(),
        params: vec![ApiParamSpec::pos(
            arg_name,
            ApiParamType::Number,
            true,
            arg_desc,
        )],
        outputs: vec![ApiPortSpec::new("out_value", ApiParamType::Number, desc)],
        is_flow: false,
        description: desc.to_string(),
    }
}

fn vector_functions() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "vector".to_string(),
            code_name: "Vector".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math.vector".to_string(),
            params: vec![
                ApiParamSpec::pos("x", ApiParamType::Number, true, "X 分量")
                    .with_default(ApiDefaultValue::Number(0.0)),
                ApiParamSpec::pos("y", ApiParamType::Number, true, "Y 分量")
                    .with_default(ApiDefaultValue::Number(0.0)),
                ApiParamSpec::pos("z", ApiParamType::Number, false, "可选 Z 分量")
                    .with_default(ApiDefaultValue::Number(0.0))
                    .omit_if_default(),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_vector",
                ApiParamType::Vector,
                "含 x, y, z 的向量 List",
            )],
            is_flow: false,
            description: "构造二维或三维向量 Vector(x, y[, z])".to_string(),
        },
        ApiEntry {
            id: "quaternion".to_string(),
            code_name: "Quaternion".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math.vector".to_string(),
            params: vec![
                ApiParamSpec::pos("rx", ApiParamType::Number, true, "RX 分量")
                    .with_default(ApiDefaultValue::Number(0.0)),
                ApiParamSpec::pos("ry", ApiParamType::Number, true, "RY 分量")
                    .with_default(ApiDefaultValue::Number(0.0)),
                ApiParamSpec::pos("rz", ApiParamType::Number, true, "RZ 分量")
                    .with_default(ApiDefaultValue::Number(0.0)),
                ApiParamSpec::pos("rw", ApiParamType::Number, true, "RW 分量")
                    .with_default(ApiDefaultValue::Number(1.0)),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_rotation",
                ApiParamType::Quaternion,
                "含 rx, ry, rz, rw 的四元数 List",
            )],
            is_flow: false,
            description: "构造旋转四元数 Quaternion(rx, ry, rz, rw)".to_string(),
        },
        ApiEntry {
            id: "vector3_length".to_string(),
            code_name: "Vector3Length".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math.vector".to_string(),
            params: vec![ApiParamSpec::pos(
                "vector",
                ApiParamType::Vector,
                true,
                "三维向量",
            )],
            outputs: vec![ApiPortSpec::new(
                "out_length",
                ApiParamType::Number,
                "向量长度（模）",
            )],
            is_flow: false,
            description: "计算三维向量长度".to_string(),
        },
        ApiEntry {
            id: "vector3_sqr_length".to_string(),
            code_name: "Vector3SqrLength".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math.vector".to_string(),
            params: vec![ApiParamSpec::pos(
                "vector",
                ApiParamType::Vector,
                true,
                "三维向量",
            )],
            outputs: vec![ApiPortSpec::new(
                "out_sqr_length",
                ApiParamType::Number,
                "向量长度平方",
            )],
            is_flow: false,
            description: "计算三维向量长度的平方（免开方）".to_string(),
        },
        ApiEntry {
            id: "vector3_add".to_string(),
            code_name: "Vector3Add".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math.vector".to_string(),
            params: vec![
                ApiParamSpec::pos("vector1", ApiParamType::Vector, true, "第一个向量"),
                ApiParamSpec::pos("vector2", ApiParamType::Vector, true, "第二个向量"),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_vector",
                ApiParamType::Vector,
                "两向量之和",
            )],
            is_flow: false,
            description: "计算两个三维向量相加".to_string(),
        },
        ApiEntry {
            id: "vector3_sub".to_string(),
            code_name: "Vector3Sub".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math.vector".to_string(),
            params: vec![
                ApiParamSpec::pos("vector1", ApiParamType::Vector, true, "被减向量"),
                ApiParamSpec::pos("vector2", ApiParamType::Vector, true, "减向量"),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_vector",
                ApiParamType::Vector,
                "vector1 - vector2",
            )],
            is_flow: false,
            description: "计算两个三维向量相减".to_string(),
        },
        ApiEntry {
            id: "vector3_scale".to_string(),
            code_name: "Vector3Scale".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math.vector".to_string(),
            params: vec![
                ApiParamSpec::pos("vector", ApiParamType::Vector, true, "目标向量"),
                ApiParamSpec::pos("scalar", ApiParamType::Number, true, "缩放标量"),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_vector",
                ApiParamType::Vector,
                "缩放后的向量",
            )],
            is_flow: false,
            description: "三维向量数乘（官方同时允许标量在前、向量在后）".to_string(),
        },
        ApiEntry {
            id: "vector3_dot".to_string(),
            code_name: "Vector3Dot".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math.vector".to_string(),
            params: vec![
                ApiParamSpec::pos("vector1", ApiParamType::Vector, true, "第一个向量"),
                ApiParamSpec::pos("vector2", ApiParamType::Vector, true, "第二个向量"),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_dot",
                ApiParamType::Number,
                "两向量的点积",
            )],
            is_flow: false,
            description: "计算两个三维向量的点积".to_string(),
        },
        ApiEntry {
            id: "vector3_cross".to_string(),
            code_name: "Vector3Cross".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math.vector".to_string(),
            params: vec![
                ApiParamSpec::pos("vector1", ApiParamType::Vector, true, "第一个向量"),
                ApiParamSpec::pos("vector2", ApiParamType::Vector, true, "第二个向量"),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_vector",
                ApiParamType::Vector,
                "两向量的叉积向量",
            )],
            is_flow: false,
            description: "计算两个三维向量的叉积".to_string(),
        },
        ApiEntry {
            id: "vector3_rotate".to_string(),
            code_name: "Vector3Rotate".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math.vector".to_string(),
            params: vec![
                ApiParamSpec::pos("quaternion", ApiParamType::Quaternion, true, "旋转四元数"),
                ApiParamSpec::pos("vector", ApiParamType::Vector, true, "待旋转向量"),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_vector",
                ApiParamType::Vector,
                "旋转后的新向量",
            )],
            is_flow: false,
            description: "使用四元数旋转三维向量".to_string(),
        },
        ApiEntry {
            id: "vector3_distance".to_string(),
            code_name: "Vector3Distance".to_string(),
            entry_kind: ApiEntryKind::MathFunc,
            scene_category: "math.vector".to_string(),
            params: vec![
                ApiParamSpec::pos("vector1", ApiParamType::Vector, true, "第一个位置向量"),
                ApiParamSpec::pos("vector2", ApiParamType::Vector, true, "第二个位置向量"),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_distance",
                ApiParamType::Number,
                "两向量之间的欧氏距离",
            )],
            is_flow: false,
            description: "计算两个三维坐标点之间的距离".to_string(),
        },
    ]
}

fn string_functions() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "string_length".to_string(),
            code_name: "Length".to_string(),
            entry_kind: ApiEntryKind::StringFileFunc,
            scene_category: "string".to_string(),
            params: vec![ApiParamSpec::pos("string", ApiParamType::String, true, "目标字符串")],
            outputs: vec![ApiPortSpec::new(
                "out_length",
                ApiParamType::Number,
                "字符串字符数",
            )],
            is_flow: false,
            description: "返回字符串长度".to_string(),
        },
        ApiEntry {
            id: "string_lower".to_string(),
            code_name: "Lower".to_string(),
            entry_kind: ApiEntryKind::StringFileFunc,
            scene_category: "string".to_string(),
            params: vec![ApiParamSpec::pos("string", ApiParamType::String, true, "目标字符串")],
            outputs: vec![ApiPortSpec::new(
                "out_string",
                ApiParamType::String,
                "全小写字符串",
            )],
            is_flow: false,
            description: "将字符串转换为小写".to_string(),
        },
        ApiEntry {
            id: "string_upper".to_string(),
            code_name: "Upper".to_string(),
            entry_kind: ApiEntryKind::StringFileFunc,
            scene_category: "string".to_string(),
            params: vec![ApiParamSpec::pos("string", ApiParamType::String, true, "目标字符串")],
            outputs: vec![ApiPortSpec::new(
                "out_string",
                ApiParamType::String,
                "全大写字符串",
            )],
            is_flow: false,
            description: "将字符串转换为大写".to_string(),
        },
        ApiEntry {
            id: "string_find".to_string(),
            code_name: "Find".to_string(),
            entry_kind: ApiEntryKind::StringFileFunc,
            scene_category: "string".to_string(),
            params: vec![
                ApiParamSpec::pos("sub_string", ApiParamType::String, true, "要查找的子串"),
                ApiParamSpec::pos("string", ApiParamType::String, true, "源字符串"),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_index",
                ApiParamType::Number,
                "首次出现的 0 基索引；未找到返回 -1",
            )],
            is_flow: false,
            description: "在源字符串中查找子串首次出现的位置".to_string(),
        },
        ApiEntry {
            id: "substring_start_length".to_string(),
            code_name: "SubString".to_string(),
            entry_kind: ApiEntryKind::StringFileFunc,
            scene_category: "string".to_string(),
            params: vec![
                ApiParamSpec::pos("string", ApiParamType::String, true, "源字符串（位置参数）"),
                ApiParamSpec::named(
                    "start",
                    "start",
                    ApiParamType::Number,
                    true,
                    "起始 0 基索引（start=）",
                ),
                ApiParamSpec::named(
                    "length",
                    "length",
                    ApiParamType::Number,
                    false,
                    "可选截取长度（length=）",
                ),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_string",
                ApiParamType::String,
                "截取的子串",
            )],
            is_flow: false,
            description: "从 start 开始截取指定长度（或至末尾）的子串".to_string(),
        },
        ApiEntry {
            id: "substring_start_end".to_string(),
            code_name: "SubString".to_string(),
            entry_kind: ApiEntryKind::StringFileFunc,
            scene_category: "string".to_string(),
            params: vec![
                ApiParamSpec::pos("string", ApiParamType::String, true, "源字符串（位置参数）"),
                ApiParamSpec::named(
                    "start",
                    "start",
                    ApiParamType::Number,
                    true,
                    "起始 0 基索引（start=）",
                ),
                ApiParamSpec::named(
                    "end",
                    "end",
                    ApiParamType::Number,
                    true,
                    "结束 0 基索引，包含该字符（end=）",
                ),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_string",
                ApiParamType::String,
                "截取的子串",
            )],
            is_flow: false,
            description: "截取 [start, end]（闭区间）范围的子串".to_string(),
        },
        ApiEntry {
            id: "substring_end_length".to_string(),
            code_name: "SubString".to_string(),
            entry_kind: ApiEntryKind::StringFileFunc,
            scene_category: "string".to_string(),
            params: vec![
                ApiParamSpec::pos("string", ApiParamType::String, true, "源字符串（位置参数）"),
                ApiParamSpec::named(
                    "end",
                    "end",
                    ApiParamType::Number,
                    true,
                    "结束 0 基索引，包含该字符（end=）",
                ),
                ApiParamSpec::named(
                    "length",
                    "length",
                    ApiParamType::Number,
                    false,
                    "可选截取长度（length=）",
                ),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_string",
                ApiParamType::String,
                "截取的子串",
            )],
            is_flow: false,
            description: "截取至 end 为止（或从开头起）的子串".to_string(),
        },
        ApiEntry {
            id: "format".to_string(),
            code_name: "Format".to_string(),
            entry_kind: ApiEntryKind::StringFileFunc,
            scene_category: "string".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "format_string",
                    ApiParamType::String,
                    true,
                    "格式化模板字符串（如 \"{0}: {1:F2}\"）",
                ),
                ApiParamSpec::variadic(
                    "args",
                    ApiParamType::Any,
                    "格式化插值参数（变长位置参数，或传入单个参数 List）",
                ),
            ],
            outputs: vec![ApiPortSpec::new(
                "out_string",
                ApiParamType::String,
                "格式化后的字符串",
            )],
            is_flow: false,
            description: "使用 .NET 格式占位符生成格式化字符串".to_string(),
        },
        ApiEntry {
            id: "to_number".to_string(),
            code_name: "ToNumber".to_string(),
            entry_kind: ApiEntryKind::StringFileFunc,
            scene_category: "string".to_string(),
            params: vec![ApiParamSpec::pos("s", ApiParamType::String, true, "数字字符串")],
            outputs: vec![ApiPortSpec::new(
                "out_number",
                ApiParamType::Number,
                "解析成功返回数值，失败返回 null",
            )],
            is_flow: false,
            description: "将字符串解析为数值（失败返回 null）".to_string(),
        },
    ]
}

fn file_functions() -> Vec<ApiEntry> {
    vec![
        ApiEntry {
            id: "file_exists".to_string(),
            code_name: "FileExists".to_string(),
            entry_kind: ApiEntryKind::StringFileFunc,
            scene_category: "conditions".to_string(),
            params: vec![ApiParamSpec::pos(
                "path",
                ApiParamType::String,
                true,
                "相对当前项目目录的文件路径",
            )],
            outputs: vec![ApiPortSpec::new(
                "out_exists",
                ApiParamType::Boolean,
                "文件是否存在",
            )],
            is_flow: false,
            description: "检查相对于当前项目目录的文件是否存在".to_string(),
        },
        ApiEntry {
            id: "get_files".to_string(),
            code_name: "GetFiles".to_string(),
            entry_kind: ApiEntryKind::StringFileFunc,
            scene_category: "files".to_string(),
            params: vec![
                ApiParamSpec::pos(
                    "path",
                    ApiParamType::String,
                    false,
                    "可选相对子目录（省略时扫描项目根目录）",
                ),
                ApiParamSpec::named(
                    "subfolders",
                    "subfolders",
                    ApiParamType::Boolean,
                    false,
                    "是否递归包含子文件夹（subfolders=）",
                )
                .with_default(ApiDefaultValue::Bool(false))
                .omit_if_default(),
            ],
            outputs: vec![ApiPortSpec::typed_object(
                "out_files",
                ApiParamType::List,
                "List",
                "文件路径字符串 List",
            )],
            is_flow: false,
            description: "列出项目目录下（或指定子目录下）的所有文件".to_string(),
        },
        ApiEntry {
            id: "get_file_extension".to_string(),
            code_name: "GetFileExtension".to_string(),
            entry_kind: ApiEntryKind::StringFileFunc,
            scene_category: "files".to_string(),
            params: vec![ApiParamSpec::pos(
                "path",
                ApiParamType::String,
                true,
                "文件路径字符串",
            )],
            outputs: vec![ApiPortSpec::new(
                "out_extension",
                ApiParamType::String,
                "含点号的扩展名（如 \".png\"），无扩展名返回 \"\"",
            )],
            is_flow: false,
            description: "获取文件路径的扩展名（含前导点号）".to_string(),
        },
    ]
}
