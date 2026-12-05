//! v3 图内核极简节点原语（`NodeKind`）与动态端口解析

use super::value::{ParamValue, PortType, Vec2};
use crate::api::catalog::{ApiCatalog, ApiEntry, ArgStyle};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// 赋值与复合赋值运算符（与 `code_gen::ast::AssignOp` 语义对齐）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AssignOp {
    /// 普通赋值 `=`
    #[default]
    Assign,
    /// 加法赋值 `+=`
    AddAssign,
    /// 减法赋值 `-=`
    SubAssign,
    /// 乘法赋值 `*=`
    MulAssign,
    /// 除法赋值 `/=`
    DivAssign,
}

/// 监听器创建原语类别
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpawnListenerKind {
    /// 全局作用域每帧监听器 `CreateListener`
    Listener,
    /// 调用方局部作用域每帧监听器 `CreateListenerLocal`
    LocalListener,
    /// 全局作用域事件监听器 `CreateEventListener`
    EventListener,
    /// 调用方局部作用域事件监听器 `CreateEventListenerLocal`
    EventListenerLocal,
}

impl SpawnListenerKind {
    /// 是否为事件监听器（需要非空 `event_name`）
    pub fn is_event(self) -> bool {
        matches!(self, Self::EventListener | Self::EventListenerLocal)
    }

    /// 返回对应的官方 `.code` 构造函数名
    pub fn code_name(self) -> &'static str {
        match self {
            Self::Listener => "CreateListener",
            Self::LocalListener => "CreateListenerLocal",
            Self::EventListener => "CreateEventListener",
            Self::EventListenerLocal => "CreateEventListenerLocal",
        }
    }
}

/// 服装状态查询模式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CosplayCheckMode {
    /// 是否当前穿着（`_state.Cosplay["id"] == true`）
    Wearing,
    /// 是否已拥有该服装（`_state.Cosplay["id"] != null`）
    Owned,
}

/// `_state` / 装备 / 服装状态查询子类型
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value")]
pub enum StateQueryKind {
    /// 直接访问 `_state` 子路径（如 `"DayTime"`、`"Position.stage"`）
    StatePath {
        /// 相对 `_state.` 的路径
        path: String,
    },
    /// 查询服装穿着或拥有状态
    CheckCosplay {
        /// 服装命名空间 ID
        cosplay_id: String,
        /// 查询模式（穿着或拥有）
        mode: CosplayCheckMode,
    },
    /// 查询成人玩具装备或拥有状态
    CheckAdultToy {
        /// 玩具枚举名称（如 `"Vibrator"`、`"PistonFuta"`）
        toy: String,
        /// `true` 生成 `== true`（已装备）；`false` 生成 `!= null`（已拥有）
        equipped_only: bool,
    },
    /// 查询手铐状态（`None` 查 `_state.Handcuffs.State`，`Some(t)` 查 `_state.Handcuffs.Type == t`）
    CheckHandcuffs {
        /// 可选手铐类型（如 `"KeyHandcuff"`）
        check_type: Option<String>,
    },
}

/// v3 极简核心节点原语（冻结节点种类膨胀，API 端口由 `ApiCatalog` 动态驱动）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum NodeKind {
    /// 条件分支控制流（带 `out_true`、`elseif_*`、`out_false` 与显式 `out_next`）
    If {
        /// 动态 `elseif` 分支数量
        #[serde(default)]
        elseif_count: usize,
    },
    /// `while` 条件循环控制流
    While,
    /// `for var in iter` 列表迭代控制流
    For {
        /// 循环迭代变量名
        var: String,
    },
    /// `break` 跳出当前循环
    Break,
    /// `return [value]` 提前退出当前标签/函数并可选设置 `_result`
    Return {
        /// 是否携带返回值输入端口
        #[serde(default)]
        has_value: bool,
    },
    /// `thread.Goto(target_label, ...)` 状态切换（保留 `out_flow` 体现下一帧生效的非终结语义）
    Goto {
        /// 目标线程表达式（缺省时在 `MissionFlow` 内默认为 `thread`，其他块默认为 `_this`）
        #[serde(default)]
        thread_expr: Option<String>,
        /// 可选静态目标标签名称（为空时通过 `label` 端口/参数动态提供）
        #[serde(default)]
        target_label: Option<String>,
    },
    /// 赋值或复合赋值语句（支持变量、成员链、下标左值）
    SetVar {
        /// 赋值目标左值表达式（如 `x`、`list.arg1`、`list["0"]`）
        target: String,
        /// 赋值运算符
        #[serde(default)]
        op: AssignOp,
    },
    /// 显式读取或写入全局变量 `Global(name[, value])`
    GlobalVar {
        /// 全局变量名
        name: String,
        /// `true` 表示带 Flow 写入；`false` 表示纯表达式读取
        #[serde(default)]
        is_write: bool,
    },
    /// 显式读取或写入当前作用域局部变量 `Local(name[, value])`
    LocalVar {
        /// 局部变量名
        name: String,
        /// `true` 表示带 Flow 写入；`false` 表示纯表达式读取
        #[serde(default)]
        is_write: bool,
    },
    /// 声明式官方 API 调用（由 `ApiCatalog` 驱动全部参数与输出端口）
    ApiCall {
        /// `ApiCatalog` 中的唯一条目 ID
        api_id: String,
    },
    /// 对象方法或线程自定义子标签调用 `target.method(...)`
    MethodCall {
        /// 可选接收者对象类型（用于静态检验官方方法与自动补全）
        #[serde(default)]
        object_type: Option<String>,
        /// 方法名称或线程子标签名
        method: String,
    },
    /// 动态或条件创建线程 `CreateThread(...)`
    SpawnThread {
        /// 可选静态目标标签名（为空时通过 `label` 端口/参数动态提供）
        #[serde(default)]
        target_label: Option<String>,
    },
    /// 动态或条件创建监听器 `CreateListener*` / `CreateEventListener*`
    SpawnListener {
        /// 监听器构造函数变体
        listener_kind: SpawnListenerKind,
        /// 可选静态目标标签名（为空时通过 `label` 端口/参数动态提供）
        #[serde(default)]
        target_label: Option<String>,
        /// 事件名称（`EventListener` / `EventListenerLocal` 必填）
        #[serde(default)]
        event_name: Option<String>,
    },
    /// 多行原生 `.code` 块逃生舱
    RawCode {
        /// 原生 `.code` 语句行
        #[serde(default)]
        lines: Vec<String>,
    },
    /// 状态/服装/玩具/手铐查询语法糖节点（纯数据表达式）
    StateQuery {
        /// 具体查询形式
        query: StateQueryKind,
    },
    /// 字面量或内联表达式辅助构造节点（纯数据表达式）
    LiteralOrExpr {
        /// 输出端口类型
        value_type: PortType,
    },
    /// 高层任务宏积木占位（留待 M3 AST 降级展开）
    Macro {
        /// 宏模板标识符
        macro_id: String,
    },
    /// 画布注释（编辑期辅助节点，不参与入口与拓扑编译）
    Comment {
        /// 注释内容
        #[serde(default)]
        text: String,
    },
    /// 画布视觉分组框（编辑期辅助节点，不参与入口与拓扑编译）
    Group {
        /// 分组标题
        #[serde(default)]
        title: String,
        /// 分组框尺寸
        #[serde(default)]
        size: Vec2,
    },
}

/// 节点动态端口规格
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortSpec {
    /// 端口 ID
    pub id: String,
    /// 端口类型
    pub port_type: PortType,
    /// 若为对象或特殊列表载体，标明对象类型（如 `"Thread"`、`"Area"`、`"List"`）
    pub object_type: Option<String>,
    /// 是否必须连接或提供值
    pub required: bool,
}

impl PortSpec {
    /// 构造控制流端口
    pub fn flow(id: &str) -> Self {
        Self {
            id: id.to_string(),
            port_type: PortType::Flow,
            object_type: None,
            required: false,
        }
    }

    /// 构造普通数据端口
    pub fn data(id: &str, port_type: PortType, required: bool) -> Self {
        Self {
            id: id.to_string(),
            port_type,
            object_type: None,
            required,
        }
    }

    /// 构造带对象类型标签的 `Object` 端口
    pub fn object(id: &str, object_type: &str, required: bool) -> Self {
        Self {
            id: id.to_string(),
            port_type: PortType::Object,
            object_type: Some(object_type.to_string()),
            required,
        }
    }

    /// 构造带对象类型标签的指定端口
    pub fn typed(id: &str, port_type: PortType, object_type: Option<&str>, required: bool) -> Self {
        Self {
            id: id.to_string(),
            port_type,
            object_type: object_type.map(ToString::to_string),
            required,
        }
    }
}

/// v3 图中的单个节点实例
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// 节点唯一 ID
    pub id: String,
    /// 节点原语种类及固有配置
    pub kind: NodeKind,
    /// 画布坐标
    #[serde(default)]
    pub position: Vec2,
    /// 节点参数绑定表（使用 `BTreeMap` 保证序列化键顺序确定）
    #[serde(default)]
    pub params: BTreeMap<String, ParamValue>,
    /// 可选节点显示标签
    #[serde(default)]
    pub label: Option<String>,
    /// 若非空且节点产生结果，将语句结果赋值给该局部变量名
    #[serde(default)]
    pub result_var: Option<String>,
    /// 若为真且节点为带控制流的调用，生成 `Local("<result_var>", expr)` 强制绑定在当前局部作用域
    #[serde(default)]
    pub bind_local: bool,
}

impl Node {
    /// 创建一个新节点实例
    pub fn new(id: &str, kind: NodeKind) -> Self {
        Self {
            id: id.to_string(),
            kind,
            position: Vec2::default(),
            params: BTreeMap::new(),
            label: None,
            result_var: None,
            bind_local: false,
        }
    }

    /// 是否为不参与控制流/编译的纯编辑期辅助节点（`Comment` / `Group`）
    pub fn is_auxiliary(&self) -> bool {
        matches!(self.kind, NodeKind::Comment { .. } | NodeKind::Group { .. })
    }

    /// 解析节点当前的全部输入端口
    pub fn input_ports(&self, catalog: &ApiCatalog) -> Vec<PortSpec> {
        match &self.kind {
            NodeKind::If { elseif_count } => {
                let mut ports = vec![
                    PortSpec::flow("in_flow"),
                    PortSpec::data("cond", PortType::Boolean, false),
                ];
                for i in 0..*elseif_count {
                    ports.push(PortSpec::data(
                        &format!("elseif_cond_{i}"),
                        PortType::Boolean,
                        false,
                    ));
                }
                ports
            }
            NodeKind::While => vec![
                PortSpec::flow("in_flow"),
                PortSpec::data("cond", PortType::Boolean, false),
            ],
            NodeKind::For { .. } => vec![
                PortSpec::flow("in_flow"),
                PortSpec::data("iter", PortType::List, false),
            ],
            NodeKind::Break | NodeKind::RawCode { .. } => {
                vec![PortSpec::flow("in_flow")]
            }
            NodeKind::Macro { macro_id } => {
                let mut ports = vec![PortSpec::flow("in_flow")];
                if let Some(spec) = lookup_macro_spec(macro_id) {
                    for p in spec.params {
                        ports.push(PortSpec::data(p.name, p.port_type, p.required));
                    }
                }
                ports
            }
            NodeKind::Return { has_value } => {
                let mut ports = vec![PortSpec::flow("in_flow")];
                if *has_value {
                    ports.push(PortSpec::data("value", PortType::Any, false));
                }
                ports
            }
            NodeKind::Goto { .. } => vec![
                PortSpec::flow("in_flow"),
                PortSpec::object("thread", "Thread", false),
                PortSpec::data("label", PortType::String, false),
                PortSpec::data("args", PortType::List, false),
            ],
            NodeKind::SetVar { .. } => vec![
                PortSpec::flow("in_flow"),
                PortSpec::data("value", PortType::Any, false),
            ],
            NodeKind::GlobalVar { is_write, .. } | NodeKind::LocalVar { is_write, .. } => {
                if *is_write {
                    vec![
                        PortSpec::flow("in_flow"),
                        PortSpec::data("value", PortType::Any, false),
                    ]
                } else {
                    Vec::new()
                }
            }
            NodeKind::ApiCall { api_id } => match catalog.get(api_id) {
                Some(entry) => api_entry_input_ports(entry),
                None => Vec::new(),
            },
            NodeKind::MethodCall {
                object_type,
                method,
            } => method_call_input_ports(catalog, object_type.as_deref(), method),
            NodeKind::SpawnThread { .. } => vec![
                PortSpec::flow("in_flow"),
                PortSpec::data("label", PortType::String, false),
                PortSpec::data("args", PortType::List, false),
            ],
            NodeKind::SpawnListener { listener_kind, .. } => {
                let mut ports = vec![
                    PortSpec::flow("in_flow"),
                    PortSpec::data("label", PortType::String, false),
                ];
                if listener_kind.is_event() {
                    ports.push(PortSpec::data("event_name", PortType::String, false));
                }
                ports.push(PortSpec::data("args", PortType::List, false));
                ports
            }
            NodeKind::StateQuery { .. }
            | NodeKind::LiteralOrExpr { .. }
            | NodeKind::Comment { .. }
            | NodeKind::Group { .. } => Vec::new(),
        }
    }

    /// 解析节点当前的全部输出端口
    pub fn output_ports(&self, catalog: &ApiCatalog) -> Vec<PortSpec> {
        match &self.kind {
            NodeKind::If { elseif_count } => {
                let mut ports = vec![PortSpec::flow("out_true")];
                for i in 0..*elseif_count {
                    ports.push(PortSpec::flow(&format!("elseif_{i}")));
                }
                ports.push(PortSpec::flow("out_false"));
                ports.push(PortSpec::flow("out_next"));
                ports
            }
            NodeKind::While => vec![PortSpec::flow("out_body"), PortSpec::flow("out_next")],
            NodeKind::For { .. } => vec![
                PortSpec::flow("out_body"),
                PortSpec::flow("out_next"),
                PortSpec::data("out_item", PortType::Any, false),
            ],
            NodeKind::Break | NodeKind::Return { .. } => Vec::new(),
            NodeKind::Goto { .. }
            | NodeKind::SetVar { .. }
            | NodeKind::RawCode { .. }
            | NodeKind::Macro { .. } => {
                vec![PortSpec::flow("out_flow")]
            }
            NodeKind::GlobalVar { is_write, .. } | NodeKind::LocalVar { is_write, .. } => {
                if *is_write {
                    vec![
                        PortSpec::flow("out_flow"),
                        PortSpec::data("out_value", PortType::Any, false),
                    ]
                } else {
                    vec![PortSpec::data("out_value", PortType::Any, false)]
                }
            }
            NodeKind::ApiCall { api_id } => match catalog.get(api_id) {
                Some(entry) => api_entry_output_ports(entry),
                None => Vec::new(),
            },
            NodeKind::MethodCall {
                object_type,
                method,
            } => method_call_output_ports(catalog, object_type.as_deref(), method),
            NodeKind::SpawnThread { .. } => vec![
                PortSpec::flow("out_flow"),
                PortSpec::object("out_thread", "Thread", false),
            ],
            NodeKind::SpawnListener { listener_kind, .. } => vec![
                PortSpec::flow("out_flow"),
                PortSpec::object(
                    "out_listener",
                    if listener_kind.is_event() {
                        "EventListener"
                    } else {
                        "Listener"
                    },
                    false,
                ),
            ],
            NodeKind::StateQuery { query } => {
                let out_type = match query {
                    StateQueryKind::CheckCosplay { .. }
                    | StateQueryKind::CheckAdultToy { .. }
                    | StateQueryKind::CheckHandcuffs { .. } => PortType::Boolean,
                    StateQueryKind::StatePath { .. } => PortType::Any,
                };
                vec![PortSpec::data("out_value", out_type, false)]
            }
            NodeKind::LiteralOrExpr { value_type } => {
                vec![PortSpec::data("out_value", *value_type, false)]
            }
            NodeKind::Comment { .. } | NodeKind::Group { .. } => Vec::new(),
        }
    }

    /// 节点是否拥有任意输入或输出 `Flow` 端口
    pub fn has_any_flow_port(&self, catalog: &ApiCatalog) -> bool {
        self.input_ports(catalog)
            .iter()
            .any(|p| p.port_type == PortType::Flow)
            || self
                .output_ports(catalog)
                .iter()
                .any(|p| p.port_type == PortType::Flow)
    }

    /// 按端口 ID 查找输入端口
    pub fn find_input_port(&self, catalog: &ApiCatalog, port_id: &str) -> Option<PortSpec> {
        self.input_ports(catalog)
            .into_iter()
            .find(|p| p.id == port_id)
    }

    /// 按端口 ID 查找输出端口
    pub fn find_output_port(&self, catalog: &ApiCatalog, port_id: &str) -> Option<PortSpec> {
        self.output_ports(catalog)
            .into_iter()
            .find(|p| p.id == port_id)
    }
}

fn api_entry_input_ports(entry: &ApiEntry) -> Vec<PortSpec> {
    let mut ports = Vec::new();
    if entry.is_flow {
        ports.push(PortSpec::flow("in_flow"));
    }
    for param in &entry.params {
        if param.arg_style == ArgStyle::ExpandedNamedMap {
            continue;
        }
        ports.push(PortSpec::typed(
            &param.name,
            PortType::from_api_param_type(param.param_type),
            param.object_type.as_deref(),
            param.required,
        ));
    }
    ports
}

fn api_entry_output_ports(entry: &ApiEntry) -> Vec<PortSpec> {
    let mut ports = Vec::new();
    if entry.is_flow {
        ports.push(PortSpec::flow("out_flow"));
    }
    for out in &entry.outputs {
        ports.push(PortSpec::typed(
            &out.id,
            PortType::from_api_param_type(out.port_type),
            out.object_type.as_deref(),
            false,
        ));
    }
    ports
}

fn matching_methods<'a>(
    catalog: &'a ApiCatalog,
    object_type: Option<&str>,
    method: &str,
) -> Vec<&'a ApiEntry> {
    match object_type {
        Some(obj) => catalog
            .methods_for_object(obj)
            .into_iter()
            .filter(|e| e.code_name == method)
            .collect(),
        None => Vec::new(),
    }
}

fn target_port_spec(object_type: Option<&str>) -> PortSpec {
    let required = object_type != Some("Thread");
    match object_type {
        Some("List") => PortSpec::typed("target", PortType::List, Some("List"), required),
        Some(obj) => PortSpec::object("target", obj, required),
        None => PortSpec::data("target", PortType::Object, required),
    }
}

fn method_call_input_ports(
    catalog: &ApiCatalog,
    object_type: Option<&str>,
    method: &str,
) -> Vec<PortSpec> {
    let matches = matching_methods(catalog, object_type, method);
    if matches.is_empty() {
        return vec![
            PortSpec::flow("in_flow"),
            target_port_spec(object_type),
            PortSpec::data("args", PortType::List, false),
        ];
    }

    let is_flow = matches.iter().any(|e| e.is_flow);
    let mut ports = Vec::new();
    if is_flow {
        ports.push(PortSpec::flow("in_flow"));
    }
    ports.push(target_port_spec(object_type));

    let mut seen = HashSet::new();
    for entry in &matches {
        for param in &entry.params {
            if param.arg_style == ArgStyle::ExpandedNamedMap {
                continue;
            }
            if seen.insert(param.name.as_str()) {
                let required = matches.iter().all(|candidate| {
                    candidate
                        .params
                        .iter()
                        .any(|p| p.name == param.name && p.required)
                });
                ports.push(PortSpec::typed(
                    &param.name,
                    PortType::from_api_param_type(param.param_type),
                    param.object_type.as_deref(),
                    required,
                ));
            }
        }
    }
    ports
}

fn method_call_output_ports(
    catalog: &ApiCatalog,
    object_type: Option<&str>,
    method: &str,
) -> Vec<PortSpec> {
    let matches = matching_methods(catalog, object_type, method);
    if matches.is_empty() {
        return vec![
            PortSpec::flow("out_flow"),
            PortSpec::data("out_result", PortType::Any, false),
        ];
    }

    let is_flow = matches.iter().any(|e| e.is_flow);
    let mut ports = Vec::new();
    if is_flow {
        ports.push(PortSpec::flow("out_flow"));
    }

    let mut seen = HashSet::new();
    for entry in matches {
        for out in &entry.outputs {
            if seen.insert(out.id.as_str()) {
                ports.push(PortSpec::typed(
                    &out.id,
                    PortType::from_api_param_type(out.port_type),
                    out.object_type.as_deref(),
                    false,
                ));
            }
        }
    }
    ports
}

/// 宏节点静态参数规格
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacroParamSpec {
    /// 参数名称（也是端口名与 `node.params` 键）
    pub name: &'static str,
    /// 参数端口类型
    pub port_type: PortType,
    /// 是否必填
    pub required: bool,
}

/// 宏节点静态元信息规格
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacroSpec {
    /// 对应 `NodeKind::Macro { macro_id }`
    pub id: &'static str,
    /// 是否为异步续接拆分型宏（需要 `thread.Goto` 续接切分，不允许在循环/函数/监听器中使用）
    pub is_async_continuation: bool,
    /// 输入参数清单
    pub params: &'static [MacroParamSpec],
}

/// 按 `macro_id` 查找内置宏静态规格
pub fn lookup_macro_spec(macro_id: &str) -> Option<&'static MacroSpec> {
    static WAIT_SECONDS_PARAMS: &[MacroParamSpec] = &[MacroParamSpec {
        name: "seconds",
        port_type: PortType::Number,
        required: true,
    }];
    static WAIT_SECONDS_SPEC: MacroSpec = MacroSpec {
        id: "wait_seconds",
        is_async_continuation: true,
        params: WAIT_SECONDS_PARAMS,
    };

    match macro_id {
        "wait_seconds" => Some(&WAIT_SECONDS_SPEC),
        _ => None,
    }
}
