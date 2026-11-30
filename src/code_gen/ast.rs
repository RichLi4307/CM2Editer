//! `.code` DSL 权威抽象语法树（AST）
//!
//! 从结构上建模 Custom Missions 2 官方 `.code` 语言的全部顶层与局部语句、
//! 表达式与调用参数形式，为声明式编译器与代码发射器提供类型安全的数据结构。

use serde::{Deserialize, Serialize};

/// 单个 `.code` 脚本模块的抽象语法树根节点
///
/// 支持顶层语句与顶层标签（Label）定义自由交替混排。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CodeModule {
    /// 模块顶层语句列表（按发射顺序排列）
    pub stmts: Vec<CodeStmt>,
}

impl CodeModule {
    /// 使用给定语句列表构造一个 `.code` 模块
    pub fn new(stmts: Vec<CodeStmt>) -> Self {
        Self { stmts }
    }

    /// 向模块末尾追加一条语句
    pub fn push(&mut self, stmt: CodeStmt) {
        self.stmts.push(stmt);
    }
}

/// `.code` 标签定义块（如 `main:`、`cp1:` 或嵌套子标签 `l:`）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LabelDef {
    /// 标签名称（合法 `.code` 标识符，不含冒号）
    pub name: String,
    /// 标签体内部语句列表（允许嵌套子标签，允许为空）
    pub body: Vec<CodeStmt>,
}

impl LabelDef {
    /// 构造一个新的标签定义
    pub fn new(name: &str, body: Vec<CodeStmt>) -> Self {
        Self {
            name: name.to_string(),
            body,
        }
    }
}

/// 赋值与复合赋值运算符
///
/// 注意：官方 `.code` 支持 `=`、`+=`、`-=`、`*=`、`/=`，不存在 `//=`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssignOp {
    /// 普通赋值 `=`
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

impl AssignOp {
    /// 返回运算符对应的 `.code` 源码符号
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Assign => "=",
            Self::AddAssign => "+=",
            Self::SubAssign => "-=",
            Self::MulAssign => "*=",
            Self::DivAssign => "/=",
        }
    }
}

/// 赋值语句左值（变量、成员属性或列表下标）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CodeLValue {
    /// 变量标识符（如 `thread`、`x`）
    Ident(String),
    /// 成员属性访问（如 `list.arg1`）
    Member {
        /// 基础左值
        base: Box<CodeLValue>,
        /// 属性名
        field: String,
    },
    /// 下标索引访问（如 `list["0"]`、`list[i]`）
    Index {
        /// 基础左值
        base: Box<CodeLValue>,
        /// 键表达式
        key: Box<CodeExpr>,
    },
    /// 原生左值逃生舱（供复杂手写左值原样发射）
    Raw(String),
}

impl CodeLValue {
    /// 构造变量左值
    pub fn ident(name: &str) -> Self {
        Self::Ident(name.to_string())
    }

    /// 构造原生左值逃生舱
    pub fn raw(expr: &str) -> Self {
        Self::Raw(expr.to_string())
    }

    /// 在当前左值上追加成员属性访问 `.field`
    pub fn member(self, field: &str) -> Self {
        Self::Member {
            base: Box::new(self),
            field: field.to_string(),
        }
    }

    /// 在当前左值上追加下标访问 `[key]`
    pub fn index(self, key: CodeExpr) -> Self {
        Self::Index {
            base: Box::new(self),
            key: Box::new(key),
        }
    }
}

/// `.code` 语句节点
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CodeStmt {
    /// 标签定义（可递归嵌套，如状态机检查点或局部监听器标签）
    Label(LabelDef),
    /// 赋值或复合赋值语句
    Assign {
        /// 赋值目标左值
        target: CodeLValue,
        /// 赋值运算符
        op: AssignOp,
        /// 右值表达式
        value: CodeExpr,
    },
    /// 表达式语句（通常为函数调用或方法调用）
    ExprStmt(CodeExpr),
    /// `if` / `elseif` / `else` 条件分支语句
    If {
        /// 主分支条件表达式
        cond: CodeExpr,
        /// 主分支语句体
        then_body: Vec<CodeStmt>,
        /// 零个或多个 `elseif` 分支 `(条件, 语句体)`
        elseifs: Vec<(CodeExpr, Vec<CodeStmt>)>,
        /// 可选 `else` 分支语句体
        else_body: Option<Vec<CodeStmt>>,
    },
    /// `while` 条件循环语句
    While {
        /// 循环条件表达式
        cond: CodeExpr,
        /// 循环体语句列表
        body: Vec<CodeStmt>,
    },
    /// `for var in iter` 迭代循环语句
    For {
        /// 迭代变量名
        var: String,
        /// 可迭代列表表达式（如 `Range(...)` 或列表变量）
        iter: CodeExpr,
        /// 循环体语句列表
        body: Vec<CodeStmt>,
    },
    /// `break` 跳出当前循环
    Break,
    /// `return [expr]` 提前退出当前标签/函数并可选设置 `_result`
    Return(Option<CodeExpr>),
    /// 多行原生 `.code` 文本（按当前缩进原样输出，供 `RawCode` 逃生舱使用）
    RawLines(Vec<String>),
    /// 单行或多行 `#` 注释（绝不使用 `//`）
    Comment(String),
    /// 显式空行（发射为不带缩进前缀的纯空行）
    BlankLine,
}

/// 一元运算符
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnaryOp {
    /// 布尔逻辑非 `!`
    Not,
    /// 一元正号 `+`
    Plus,
    /// 一元负号 `-`
    Neg,
}

impl UnaryOp {
    /// 返回一元运算符对应的 `.code` 源码符号
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Not => "!",
            Self::Plus => "+",
            Self::Neg => "-",
        }
    }
}

/// 二元运算符（完整覆盖官方 `.code` 14 级优先级表）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinaryOp {
    /// 幂运算 `**`
    Pow,
    /// 乘法 `*`
    Mul,
    /// 浮点/常规除法 `/`
    Div,
    /// 整数向下取整除法 `//`（注意：`//` 是运算符，绝非注释）
    FloorDiv,
    /// 取模 `%`
    Mod,
    /// 加法或字符串拼接 `+`
    Add,
    /// 减法 `-`
    Sub,
    /// 列表成员检查 `in`
    In,
    /// 小于 `<`
    Lt,
    /// 小于等于 `<=`
    Le,
    /// 大于 `>`
    Gt,
    /// 大于等于 `>=`
    Ge,
    /// 相等 `==`
    Eq,
    /// 不等 `!=`
    Ne,
    /// 非短路布尔逻辑与 `&`（两侧均会求值）
    And,
    /// 布尔逻辑异或 `^`
    Xor,
    /// 非短路布尔逻辑或 `|`（两侧均会求值）
    Or,
    /// 短路布尔逻辑与 `&&`
    ShortAnd,
    /// 短路布尔逻辑或 `||`
    ShortOr,
}

impl BinaryOp {
    /// 返回二元运算符对应的 `.code` 源码符号
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pow => "**",
            Self::Mul => "*",
            Self::Div => "/",
            Self::FloorDiv => "//",
            Self::Mod => "%",
            Self::Add => "+",
            Self::Sub => "-",
            Self::In => "in",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::Eq => "==",
            Self::Ne => "!=",
            Self::And => "&",
            Self::Xor => "^",
            Self::Or => "|",
            Self::ShortAnd => "&&",
            Self::ShortOr => "||",
        }
    }

    /// 返回用于括号最小化的运算符优先级数值（数值越大优先级越高）
    pub fn precedence(self) -> u8 {
        match self {
            Self::Pow => 11,
            Self::Mul | Self::Div | Self::FloorDiv | Self::Mod => 10,
            Self::Add | Self::Sub => 9,
            Self::In => 8,
            Self::Lt | Self::Le | Self::Gt | Self::Ge => 7,
            Self::Eq | Self::Ne => 6,
            Self::And => 5,
            Self::Xor => 4,
            Self::Or => 3,
            Self::ShortAnd => 2,
            Self::ShortOr => 1,
        }
    }
}

/// 函数或方法调用参数（严格区分位置参数与命名参数）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CallArg {
    /// 位置参数（进入目标作用域 `_args` 列表）
    Positional(CodeExpr),
    /// 命名参数 `key=value`（直接绑定为目标作用域局部变量）
    Named(String, CodeExpr),
}

impl CallArg {
    /// 构造位置参数
    pub fn pos(expr: CodeExpr) -> Self {
        Self::Positional(expr)
    }

    /// 构造命名参数 `name=expr`
    pub fn named(name: &str, expr: CodeExpr) -> Self {
        Self::Named(name.to_string(), expr)
    }
}

/// `.code` 表达式节点
///
/// 禁止任何 `[...]` 或 `{...}` 字面量语法；集合与复合数值类型均通过专用变体
/// 发射为 `CreateList(...)` / `Vector(...)` / `Quaternion(...)` / `Color(...)` / `Range(...)`。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CodeExpr {
    /// 空值常量 `null`
    Null,
    /// 布尔常量 `true` / `false`
    Bool(bool),
    /// 数值常量（整数或浮点）
    Number(f64),
    /// 字符串字面量
    String(String),
    /// 变量或内置全局变量标识符（如 `_state`、`_this`、`thread`）
    Ident(String),
    /// 成员属性访问 `base.field`
    Member {
        /// 基础表达式
        base: Box<CodeExpr>,
        /// 属性名
        field: String,
    },
    /// 下标索引访问 `base[key]`
    Index {
        /// 基础表达式
        base: Box<CodeExpr>,
        /// 索引键表达式
        key: Box<CodeExpr>,
    },
    /// 一元运算表达式
    Unary {
        /// 一元运算符
        op: UnaryOp,
        /// 操作数表达式
        expr: Box<CodeExpr>,
    },
    /// 二元运算表达式
    Binary {
        /// 左操作数
        left: Box<CodeExpr>,
        /// 二元运算符
        op: BinaryOp,
        /// 右操作数
        right: Box<CodeExpr>,
    },
    /// 全局函数或标签函数调用 `func(args...)`
    Call {
        /// 函数或标签名称
        func: String,
        /// 参数列表（支持位置与命名参数混用）
        args: Vec<CallArg>,
    },
    /// 对象方法或线程子标签调用 `target.method(args...)`
    MethodCall {
        /// 目标对象表达式
        target: Box<CodeExpr>,
        /// 方法名称
        method: String,
        /// 参数列表（支持位置与命名参数混用）
        args: Vec<CallArg>,
    },
    /// 列表构造 `CreateList(args...)`
    CreateList(Vec<CallArg>),
    /// 向量构造 `Vector(x, y[, z])`
    Vector {
        /// X 分量
        x: Box<CodeExpr>,
        /// Y 分量
        y: Box<CodeExpr>,
        /// 可选 Z 分量
        z: Option<Box<CodeExpr>>,
    },
    /// 四元数构造 `Quaternion(rx, ry, rz, rw)`
    Quaternion {
        /// X 分量
        rx: Box<CodeExpr>,
        /// Y 分量
        ry: Box<CodeExpr>,
        /// Z 分量
        rz: Box<CodeExpr>,
        /// W 分量
        rw: Box<CodeExpr>,
    },
    /// 颜色构造 `Color(r, g, b[, a])`
    Color {
        /// 红色分量
        r: Box<CodeExpr>,
        /// 绿色分量
        g: Box<CodeExpr>,
        /// 蓝色分量
        b: Box<CodeExpr>,
        /// 可选透明度分量
        a: Option<Box<CodeExpr>>,
    },
    /// 整数序列构造 `Range([start, ]stop[, step])`
    Range {
        /// 可选起始值
        start: Option<Box<CodeExpr>>,
        /// 结束值（不包含）
        stop: Box<CodeExpr>,
        /// 可选步长
        step: Option<Box<CodeExpr>>,
    },
    /// 原生表达式文本（供内联表达式逃生舱原样发射）
    RawExpr(String),
}

impl CodeExpr {
    /// 构造标识符表达式
    pub fn ident(name: &str) -> Self {
        Self::Ident(name.to_string())
    }

    /// 构造字符串字面量表达式
    pub fn string(value: &str) -> Self {
        Self::String(value.to_string())
    }

    /// 构造全局/标签函数调用表达式
    pub fn call(func: &str, args: Vec<CallArg>) -> Self {
        Self::Call {
            func: func.to_string(),
            args,
        }
    }

    /// 在当前表达式上构造方法调用 `self.method(args...)`
    pub fn method_call(self, method: &str, args: Vec<CallArg>) -> Self {
        Self::MethodCall {
            target: Box::new(self),
            method: method.to_string(),
            args,
        }
    }

    /// 在当前表达式上构造成员属性访问 `self.field`
    pub fn member(self, field: &str) -> Self {
        Self::Member {
            base: Box::new(self),
            field: field.to_string(),
        }
    }

    /// 在当前表达式上构造下标访问 `self[key]`
    pub fn index(self, key: CodeExpr) -> Self {
        Self::Index {
            base: Box::new(self),
            key: Box::new(key),
        }
    }

    /// 构造一元运算表达式
    pub fn unary(op: UnaryOp, expr: CodeExpr) -> Self {
        Self::Unary {
            op,
            expr: Box::new(expr),
        }
    }

    /// 构造二元运算表达式
    pub fn binary(left: CodeExpr, op: BinaryOp, right: CodeExpr) -> Self {
        Self::Binary {
            left: Box::new(left),
            op,
            right: Box::new(right),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ast_json_roundtrip() {
        let module = CodeModule::new(vec![
            CodeStmt::Comment("header".to_string()),
            CodeStmt::BlankLine,
            CodeStmt::Assign {
                target: CodeLValue::raw("arr[i].field"),
                op: AssignOp::Assign,
                value: CodeExpr::Number(42.0),
            },
            CodeStmt::Assign {
                target: CodeLValue::ident("t"),
                op: AssignOp::Assign,
                value: CodeExpr::call("CreateThread", vec![CallArg::pos(CodeExpr::string("main"))]),
            },
            CodeStmt::Label(LabelDef::new(
                "main",
                vec![
                    CodeStmt::If {
                        cond: CodeExpr::binary(
                            CodeExpr::ident("_state").member("DayTime"),
                            BinaryOp::ShortAnd,
                            CodeExpr::binary(
                                CodeExpr::ident("_state")
                                    .member("Cosplay")
                                    .index(CodeExpr::string("Maid")),
                                BinaryOp::Eq,
                                CodeExpr::Bool(true),
                            ),
                        ),
                        then_body: vec![CodeStmt::ExprStmt(CodeExpr::call(
                            "Log",
                            vec![CallArg::pos(CodeExpr::string("ready"))],
                        ))],
                        elseifs: vec![(
                            CodeExpr::unary(UnaryOp::Not, CodeExpr::ident("_stagechanged")),
                            vec![CodeStmt::Return(Some(CodeExpr::Null))],
                        )],
                        else_body: Some(vec![CodeStmt::Break]),
                    },
                    CodeStmt::For {
                        var: "i".to_string(),
                        iter: CodeExpr::Range {
                            start: Some(Box::new(CodeExpr::Number(0.0))),
                            stop: Box::new(CodeExpr::Number(5.0)),
                            step: Some(Box::new(CodeExpr::Number(1.0))),
                        },
                        body: vec![CodeStmt::While {
                            cond: CodeExpr::Bool(false),
                            body: vec![CodeStmt::RawLines(vec!["# inline".to_string()])],
                        }],
                    },
                ],
            )),
        ]);

        let Ok(json) = serde_json::to_string_pretty(&module) else {
            panic!("failed to serialize CodeModule");
        };
        let Ok(decoded) = serde_json::from_str::<CodeModule>(&json) else {
            panic!("failed to deserialize CodeModule");
        };
        assert_eq!(module, decoded);
    }

    #[test]
    fn test_binary_operator_precedence_order() {
        assert!(BinaryOp::Pow.precedence() > BinaryOp::Mul.precedence());
        assert_eq!(BinaryOp::Mul.precedence(), BinaryOp::FloorDiv.precedence());
        assert_eq!(BinaryOp::FloorDiv.precedence(), BinaryOp::Div.precedence());
        assert_eq!(BinaryOp::Mod.precedence(), BinaryOp::Mul.precedence());
        assert!(BinaryOp::Mul.precedence() > BinaryOp::Add.precedence());
        assert_eq!(BinaryOp::Add.precedence(), BinaryOp::Sub.precedence());
        assert!(BinaryOp::Add.precedence() > BinaryOp::In.precedence());
        assert!(BinaryOp::In.precedence() > BinaryOp::Lt.precedence());
        assert!(BinaryOp::Lt.precedence() > BinaryOp::Eq.precedence());
        assert!(BinaryOp::Eq.precedence() > BinaryOp::And.precedence());
        assert!(BinaryOp::And.precedence() > BinaryOp::Xor.precedence());
        assert!(BinaryOp::Xor.precedence() > BinaryOp::Or.precedence());
        assert!(BinaryOp::Or.precedence() > BinaryOp::ShortAnd.precedence());
        assert!(BinaryOp::ShortAnd.precedence() > BinaryOp::ShortOr.precedence());
    }

    #[test]
    fn test_operator_symbols() {
        assert_eq!(AssignOp::Assign.as_str(), "=");
        assert_eq!(AssignOp::AddAssign.as_str(), "+=");
        assert_eq!(AssignOp::SubAssign.as_str(), "-=");
        assert_eq!(AssignOp::MulAssign.as_str(), "*=");
        assert_eq!(AssignOp::DivAssign.as_str(), "/=");

        assert_eq!(UnaryOp::Not.as_str(), "!");
        assert_eq!(UnaryOp::Plus.as_str(), "+");
        assert_eq!(UnaryOp::Neg.as_str(), "-");

        assert_eq!(BinaryOp::Pow.as_str(), "**");
        assert_eq!(BinaryOp::FloorDiv.as_str(), "//");
        assert_eq!(BinaryOp::In.as_str(), "in");
        assert_eq!(BinaryOp::And.as_str(), "&");
        assert_eq!(BinaryOp::Xor.as_str(), "^");
        assert_eq!(BinaryOp::Or.as_str(), "|");
        assert_eq!(BinaryOp::ShortAnd.as_str(), "&&");
        assert_eq!(BinaryOp::ShortOr.as_str(), "||");
    }
}
