//! v3 图内核基础值类型、端口类型与三态参数契约

use crate::api::catalog::{ApiDefaultValue, ApiParamType};
use serde::{Deserialize, Serialize};

/// 画布二维坐标
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Vec2 {
    /// X 坐标
    pub x: f32,
    /// Y 坐标
    pub y: f32,
}

impl Vec2 {
    /// 构造二维坐标
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// v3 图端口数据类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PortType {
    /// 控制流执行端口
    Flow,
    /// 数值类型（整数或浮点）
    Number,
    /// 字符串类型
    String,
    /// 布尔类型
    Boolean,
    /// 官方 `List`（兼作数组与字典）
    List,
    /// 游戏对象引用（`Thread`、`Area`、`NPC` 等）
    Object,
    /// 二维/三维向量（底层为 `List`）
    Vector,
    /// 四元数（底层为 `List`）
    Quaternion,
    /// RGBA 颜色（底层为 `List`）
    Color,
    /// 任意数据类型
    Any,
}

impl PortType {
    /// 将声明式 API 参数类型映射为图端口类型
    pub fn from_api_param_type(api_type: ApiParamType) -> Self {
        match api_type {
            ApiParamType::Number => Self::Number,
            ApiParamType::String | ApiParamType::Enum | ApiParamType::Namespace => Self::String,
            ApiParamType::Boolean => Self::Boolean,
            ApiParamType::List => Self::List,
            ApiParamType::Object => Self::Object,
            ApiParamType::Vector => Self::Vector,
            ApiParamType::Quaternion => Self::Quaternion,
            ApiParamType::Color => Self::Color,
            ApiParamType::Any => Self::Any,
        }
    }

    /// 是否为数据端口（非控制流）
    pub fn is_data(self) -> bool {
        self != Self::Flow
    }

    /// 判断源端口类型是否可以连接到目标端口类型
    ///
    /// - `Flow` 仅能连接 `Flow`；
    /// - `Any` 与任何数据端口双向兼容；
    /// - 因 `.code` 中 `Vector`/`Quaternion`/`Color` 底层均为 `List`，`List` 与这三者双向兼容。
    pub fn is_compatible(source: Self, target: Self) -> bool {
        if source == Self::Flow || target == Self::Flow {
            return source == Self::Flow && target == Self::Flow;
        }
        if source == target || source == Self::Any || target == Self::Any {
            return true;
        }
        matches!(
            (source, target),
            (
                Self::List,
                Self::Vector | Self::Quaternion | Self::Color
            ) | (
                Self::Vector | Self::Quaternion | Self::Color,
                Self::List
            )
        )
    }
}

/// 结构化一元运算符（`ParamValue::Op` 专用）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParamUnaryOp {
    /// 逻辑非 `!`
    Not,
    /// 一元正号 `+`
    Plus,
    /// 一元负号 `-`
    Neg,
}

/// 结构化二元运算符（完整覆盖官方 `.code` 14 级常用二元运算）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParamBinaryOp {
    /// 幂运算 `**`
    Pow,
    /// 乘法 `*`
    Mul,
    /// 常规除法 `/`
    Div,
    /// 整数向下取整除法 `//`
    FloorDiv,
    /// 取模 `%`
    Mod,
    /// 加法/拼接 `+`
    Add,
    /// 减法 `-`
    Sub,
    /// 成员检查 `in`
    In,
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
    /// `==`
    Eq,
    /// `!=`
    Ne,
    /// 非短路与 `&`
    And,
    /// 异或 `^`
    Xor,
    /// 非短路或 `|`
    Or,
    /// 短路与 `&&`
    ShortAnd,
    /// 短路或 `||`
    ShortOr,
}

/// 面向积木表单的轻量结构化表达式槽位（复用 `ParamValue` 作为子操作数）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op_kind")]
pub enum ParamExpr {
    /// 一元运算
    Unary {
        /// 运算符
        op: ParamUnaryOp,
        /// 操作数
        operand: ParamValue,
    },
    /// 二元运算
    Binary {
        /// 运算符
        op: ParamBinaryOp,
        /// 左操作数
        left: ParamValue,
        /// 右操作数
        right: ParamValue,
    },
    /// `List`/字典成员属性访问 `target.field`（禁用于对象无参方法，方法必须走 `MethodCall`）
    Member {
        /// 目标表达式
        target: ParamValue,
        /// 成员字段名
        field: String,
    },
    /// 数组/字典下标访问 `target[key]`
    Index {
        /// 目标表达式
        target: ParamValue,
        /// 索引/键表达式
        key: ParamValue,
    },
}

/// 统一三态/多态参数值（常量 / 连线引用 / 变量点选 / 结构化表达式 / 逃生舱）
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value")]
pub enum ParamValue {
    /// 显式空值 `null`
    #[default]
    Null,
    /// Data 连线引用上游节点的输出端口
    Ref {
        /// 上游节点 ID
        node: String,
        /// 上游输出端口 ID
        port: String,
    },
    /// 显式点选当前作用域已命名变量（如 `subtitles`、`zone`、`timer`、`data`）
    Var(String),
    /// 面向积木的轻量结构化表达式（Unary / Binary / Member / Index）
    Op(Box<ParamExpr>),
    /// 内联 `.code` 原生表达式专家逃生舱（经 `CodeExpr::RawExpr` 发射）
    Expr(String),
    /// 强类型编译期字面常量
    Literal(ApiDefaultValue),
    /// 位置列表组合值（供 `CreateList` / `CallFunction` 参数列表等使用）
    List(Vec<ParamValue>),
    /// 命名键值对映射（供 `ExpandedNamedMap` 透传参数使用）
    Map(Vec<(String, ParamValue)>),
}

impl ParamValue {
    /// 构造端口引用参数
    pub fn ref_port(node: &str, port: &str) -> Self {
        Self::Ref {
            node: node.to_string(),
            port: port.to_string(),
        }
    }

    /// 构造作用域变量引用参数
    pub fn var(name: &str) -> Self {
        Self::Var(name.to_string())
    }

    /// 构造一元结构化表达式参数
    pub fn unary(op: ParamUnaryOp, operand: ParamValue) -> Self {
        Self::Op(Box::new(ParamExpr::Unary { op, operand }))
    }

    /// 构造二元结构化表达式参数
    pub fn binary(op: ParamBinaryOp, left: ParamValue, right: ParamValue) -> Self {
        Self::Op(Box::new(ParamExpr::Binary { op, left, right }))
    }

    /// 构造 `List` 成员属性访问参数 `target.field`
    pub fn member(target: ParamValue, field: &str) -> Self {
        Self::Op(Box::new(ParamExpr::Member {
            target,
            field: field.to_string(),
        }))
    }

    /// 构造下标访问参数 `target[key]`
    pub fn index(target: ParamValue, key: ParamValue) -> Self {
        Self::Op(Box::new(ParamExpr::Index { target, key }))
    }

    /// 构造内联 `.code` 表达式逃生舱参数
    pub fn expr(raw: &str) -> Self {
        Self::Expr(raw.to_string())
    }

    /// 构造布尔常量参数
    pub fn bool(value: bool) -> Self {
        Self::Literal(ApiDefaultValue::Bool(value))
    }

    /// 构造数值常量参数
    pub fn number(value: f64) -> Self {
        Self::Literal(ApiDefaultValue::Number(value))
    }

    /// 构造字符串常量参数
    pub fn string(value: &str) -> Self {
        Self::Literal(ApiDefaultValue::String(value.to_string()))
    }

    /// 构造三维向量常量参数
    pub fn vec3(x: f64, y: f64, z: f64) -> Self {
        Self::Literal(ApiDefaultValue::Vec3([x, y, z]))
    }

    /// 构造四元数常量参数
    pub fn quat(rx: f64, ry: f64, rz: f64, rw: f64) -> Self {
        Self::Literal(ApiDefaultValue::Quat([rx, ry, rz, rw]))
    }

    /// 构造 RGBA 颜色常量参数
    pub fn color(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self::Literal(ApiDefaultValue::Color([r, g, b, a]))
    }
}
