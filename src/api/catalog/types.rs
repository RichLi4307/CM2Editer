//! v3 单一声明式官方 API 目录核心数据结构
//!
//! 严格独立于图内核、代码生成器与旧版 `definitions.rs` / `method_registry.rs`，
//! 所有类型均支持 `serde::Serialize` / `serde::Deserialize`，可直接作为 M2 Tauri v2 IPC 契约。

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 声明式 API 参数默认值（强类型，适配 M1.5 编译与 M2 Tauri IPC）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value")]
pub enum ApiDefaultValue {
    /// 空值 `null`
    Null,
    /// 布尔默认值
    Bool(bool),
    /// 数值默认值
    Number(f64),
    /// 字符串默认值
    String(String),
    /// 三维向量 `[x, y, z]`
    Vec3([f64; 3]),
    /// 四元数 `[rx, ry, rz, rw]`
    Quat([f64; 4]),
    /// RGBA 颜色 `[r, g, b, a]`
    Color([f64; 4]),
}

/// 声明式 API 参数与端口数据类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApiParamType {
    /// 数值（整数或浮点）
    Number,
    /// 字符串
    String,
    /// 布尔值
    Boolean,
    /// 官方 `List`（兼作数组与字典）
    List,
    /// 官方游戏对象引用（`Thread`、`Area`、`NPC` 等）
    Object,
    /// 三维/二维向量（内部为 `List`）
    Vector,
    /// 四元数（内部为 `List`）
    Quaternion,
    /// 颜色（内部为 `List`）
    Color,
    /// 受限枚举字符串（关联 `enum_id`）
    Enum,
    /// 命名空间资源键（如 cosplay 名、场景预设）
    Namespace,
    /// 任意类型
    Any,
}

/// `.code` 函数/方法调用的参数传递形态
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "name")]
pub enum ArgStyle {
    /// 位置参数（按序放入目标作用域 `_args`）
    Positional,
    /// 强制命名参数（发射为 `code_name=expr`）
    Named(String),
    /// 变长位置参数（如 `CreateList`、`Format`、`Min`、`Max`、`EquipCosplay`）
    VariadicPositional,
    /// 展开的参数映射表（把用户透传的键值对展开为 `k=v`，如 `CreateThread` / `Goto` / `CreateListener`）
    ExpandedNamedMap,
}

/// API 条目分类
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "object_type")]
pub enum ApiEntryKind {
    /// 通用全局函数（General）
    GlobalFunc,
    /// 游戏玩法/图形/音频函数
    GameFunc,
    /// 标准数学与向量函数
    MathFunc,
    /// 字符串与文件函数
    StringFileFunc,
    /// 对象构造函数（`Create*` / `Copy`）
    Constructor,
    /// 对象方法（携带所属对象类型名，通用方法为 `"Common"`）
    Method(String),
    /// 内置只读/特殊全局变量（`_state`、`_time` 等）
    GlobalState,
}

/// 单个 API 参数规格
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiParamSpec {
    /// 参数展示与内部绑定名称
    pub name: String,
    /// 参数数据类型
    pub param_type: ApiParamType,
    /// `.code` 传参形态（位置 / 命名 / 变长 / 展开映射）
    pub arg_style: ArgStyle,
    /// 是否为必选参数
    pub required: bool,
    /// 可选默认值
    pub default: Option<ApiDefaultValue>,
    /// 当参数值等于默认值时，代码生成是否省略该参数
    pub omit_if_default: bool,
    /// 若 `param_type == Enum` 或提供候选值，对应的枚举表 ID
    pub enum_id: Option<String>,
    /// 若 `param_type == Object`，期望的对象类型（如 `"Area"`、`"Zone"`、`"Thread"`）
    pub object_type: Option<String>,
    /// 参数用途说明
    pub description: String,
}

impl ApiParamSpec {
    /// 构造位置参数规格
    pub fn pos(name: &str, param_type: ApiParamType, required: bool, description: &str) -> Self {
        Self {
            name: name.to_string(),
            param_type,
            arg_style: ArgStyle::Positional,
            required,
            default: None,
            omit_if_default: false,
            enum_id: None,
            object_type: None,
            description: description.to_string(),
        }
    }

    /// 构造强制命名参数规格（`code_key=expr`）
    pub fn named(
        name: &str,
        code_key: &str,
        param_type: ApiParamType,
        required: bool,
        description: &str,
    ) -> Self {
        Self {
            name: name.to_string(),
            param_type,
            arg_style: ArgStyle::Named(code_key.to_string()),
            required,
            default: None,
            omit_if_default: false,
            enum_id: None,
            object_type: None,
            description: description.to_string(),
        }
    }

    /// 构造变长位置参数规格
    pub fn variadic(name: &str, param_type: ApiParamType, description: &str) -> Self {
        Self {
            name: name.to_string(),
            param_type,
            arg_style: ArgStyle::VariadicPositional,
            required: false,
            default: None,
            omit_if_default: false,
            enum_id: None,
            object_type: None,
            description: description.to_string(),
        }
    }

    /// 构造展开的透传命名参数映射规格
    pub fn expanded_map(name: &str, description: &str) -> Self {
        Self {
            name: name.to_string(),
            param_type: ApiParamType::List,
            arg_style: ArgStyle::ExpandedNamedMap,
            required: false,
            default: None,
            omit_if_default: true,
            enum_id: None,
            object_type: None,
            description: description.to_string(),
        }
    }

    /// 附加默认值
    pub fn with_default(mut self, default: ApiDefaultValue) -> Self {
        self.default = Some(default);
        self
    }

    /// 标记默认值时省略发射
    pub fn omit_if_default(mut self) -> Self {
        self.omit_if_default = true;
        self
    }

    /// 附加枚举 ID
    pub fn with_enum(mut self, enum_id: &str) -> Self {
        self.enum_id = Some(enum_id.to_string());
        self
    }

    /// 附加期望对象类型
    pub fn with_object_type(mut self, object_type: &str) -> Self {
        self.object_type = Some(object_type.to_string());
        self
    }
}

/// API 输出端口规格
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiPortSpec {
    /// 端口标识（如 `"out_value"`、`"out_area"`）
    pub id: String,
    /// 输出数据类型
    pub port_type: ApiParamType,
    /// 若输出为对象或特殊载体，标明对象类型名（供 M2 前端按类型过滤方法）
    pub object_type: Option<String>,
    /// 输出端口说明
    pub description: String,
}

impl ApiPortSpec {
    /// 构造普通数据输出端口
    pub fn new(id: &str, port_type: ApiParamType, description: &str) -> Self {
        Self {
            id: id.to_string(),
            port_type,
            object_type: None,
            description: description.to_string(),
        }
    }

    /// 构造带对象类型标签的输出端口
    pub fn object(id: &str, object_type: &str, description: &str) -> Self {
        Self {
            id: id.to_string(),
            port_type: ApiParamType::Object,
            object_type: Some(object_type.to_string()),
            description: description.to_string(),
        }
    }

    /// 构造带对象类型标签的特定端口类型（如 `List`）
    pub fn typed_object(
        id: &str,
        port_type: ApiParamType,
        object_type: &str,
        description: &str,
    ) -> Self {
        Self {
            id: id.to_string(),
            port_type,
            object_type: Some(object_type.to_string()),
            description: description.to_string(),
        }
    }
}

/// 单条官方 API 声明式条目
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiEntry {
    /// 目录唯一标识符（多形态重载各自独立，如 `"create_area_sphere"`）
    pub id: String,
    /// `.code` 中真实函数名、方法名或全局变量名（如 `"CreateArea"`、`"Goto"`、`"_state"`）
    pub code_name: String,
    /// 条目分类
    pub entry_kind: ApiEntryKind,
    /// 场景面板分类键（用于前端节点库分组）
    pub scene_category: String,
    /// 参数列表（顺序决定位置参数顺序）
    ///
    /// **M1.5 编译器契约**：发射调用参数时必须严格按 `params` 声明顺序逐项发射，
    /// 禁止将 `Positional` 与 `Named` 分组重排（如 `OwnCosplay`、`List.Insert`、`Text.Add`、`SetButtons`）。
    pub params: Vec<ApiParamSpec>,
    /// 输出端口列表
    pub outputs: Vec<ApiPortSpec>,
    /// 是否默认作为有控制流边（Flow）的语句节点；`false` 表示纯数据表达式可直接内联
    pub is_flow: bool,
    /// 官方语义描述
    pub description: String,
}

/// 单一声明式官方 `.code` API 目录
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(from = "ApiCatalogWire")]
pub struct ApiCatalog {
    entries: Vec<ApiEntry>,
    #[serde(skip)]
    index_by_id: HashMap<String, usize>,
}

#[derive(Deserialize)]
struct ApiCatalogWire {
    entries: Vec<ApiEntry>,
}

impl From<ApiCatalogWire> for ApiCatalog {
    fn from(wire: ApiCatalogWire) -> Self {
        Self::from_entries(wire.entries)
    }
}

impl PartialEq for ApiCatalog {
    fn eq(&self, other: &Self) -> bool {
        self.entries == other.entries
    }
}

impl ApiCatalog {
    /// 由条目列表构造目录并建立索引
    pub fn from_entries(entries: Vec<ApiEntry>) -> Self {
        let mut catalog = Self {
            entries,
            index_by_id: HashMap::new(),
        };
        catalog.rebuild_index();
        catalog
    }

    /// 反序列化后重建 ID 索引表
    pub fn rebuild_index(&mut self) {
        self.index_by_id.clear();
        for (idx, entry) in self.entries.iter().enumerate() {
            self.index_by_id.insert(entry.id.clone(), idx);
        }
    }

    /// 返回全部 API 条目切片
    pub fn entries(&self) -> &[ApiEntry] {
        &self.entries
    }

    /// 返回目录条目总数
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 目录是否为空
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 按唯一 `id` 查找条目
    pub fn get(&self, id: &str) -> Option<&ApiEntry> {
        self.index_by_id
            .get(id)
            .and_then(|&idx| self.entries.get(idx))
    }

    /// 按 `.code` 真实名称查找所有匹配的重载条目
    pub fn by_code_name(&self, code_name: &str) -> Vec<&ApiEntry> {
        self.entries
            .iter()
            .filter(|entry| entry.code_name == code_name)
            .collect()
    }

    /// 返回指定对象类型的全部方法（自动包含 `"Common"` 通用方法）
    pub fn methods_for_object(&self, object_type: &str) -> Vec<&ApiEntry> {
        self.entries
            .iter()
            .filter(|entry| match &entry.entry_kind {
                ApiEntryKind::Method(obj) => obj == object_type || obj == "Common",
                _ => false,
            })
            .collect()
    }

    /// 返回全部对象构造函数条目
    pub fn constructors(&self) -> Vec<&ApiEntry> {
        self.entries
            .iter()
            .filter(|entry| matches!(entry.entry_kind, ApiEntryKind::Constructor))
            .collect()
    }

    /// 返回全部内置全局变量条目
    pub fn global_states(&self) -> Vec<&ApiEntry> {
        self.entries
            .iter()
            .filter(|entry| matches!(entry.entry_kind, ApiEntryKind::GlobalState))
            .collect()
    }
}
