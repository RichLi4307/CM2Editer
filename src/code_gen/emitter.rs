//! `.code` 权威代码发射器
//!
//! 将 [`CodeModule`] / [`CodeStmt`] / [`CodeExpr`] 发射为符合官方 `.code` 词法与语法规范的文本：
//! - 严格使用单个 Tab（`\t`）缩进；
//! - 仅标签定义后带冒号 `:`，`if` / `elseif` / `else` / `while` / `for` 后不加冒号，且默认不套外层括号；
//! - 注释仅使用 `#`（绝不使用 `//`）；
//! - 负数与一元负号自动加括号保护 `(-x)`；
//! - 集合与复合对象一律通过 `CreateList(...)` / `Vector(...)` / `Quaternion(...)` / `Color(...)` / `Range(...)` 发射；
//! - 绝不在标签末尾自动追加 `_result = null`。

use super::ast::{
    BinaryOp, CallArg, CodeExpr, CodeLValue, CodeModule, CodeStmt, LabelDef, UnaryOp,
};
use super::formatter::CodeFormatter;

/// `.code` AST 权威代码发射器
#[derive(Debug, Clone, Copy, Default)]
pub struct CodeEmitter;

impl CodeEmitter {
    /// 将完整的 `.code` AST 模块发射为脚本文本
    pub fn emit(module: &CodeModule) -> String {
        let mut formatter = CodeFormatter::new();
        for stmt in &module.stmts {
            Self::write_stmt(&mut formatter, stmt);
        }
        formatter.into_content()
    }

    /// 将单条语句发射为 `.code` 文本（含末尾换行）
    pub fn emit_stmt(stmt: &CodeStmt) -> String {
        let mut formatter = CodeFormatter::new();
        Self::write_stmt(&mut formatter, stmt);
        formatter.into_content()
    }

    /// 将单个表达式发射为 `.code` 表达式文本
    pub fn emit_expr(expr: &CodeExpr) -> String {
        match expr {
            CodeExpr::Null => "null".to_string(),
            CodeExpr::Bool(b) => {
                if *b {
                    "true".to_string()
                } else {
                    "false".to_string()
                }
            }
            CodeExpr::Number(n) => Self::format_number(*n),
            CodeExpr::String(s) => Self::escape_string(s),
            CodeExpr::Ident(name) => name.clone(),
            CodeExpr::Member { base, field } => {
                format!("{}.{}", Self::emit_receiver(base), field)
            }
            CodeExpr::Index { base, key } => {
                format!("{}[{}]", Self::emit_receiver(base), Self::emit_expr(key))
            }
            CodeExpr::Unary { op, expr: inner } => match op {
                UnaryOp::Neg => {
                    let rendered = Self::emit_expr(inner);
                    if matches!(
                        inner.as_ref(),
                        CodeExpr::Binary { .. } | CodeExpr::Unary { .. } | CodeExpr::RawExpr(_)
                    ) {
                        format!("(-({rendered}))")
                    } else {
                        format!("(-{rendered})")
                    }
                }
                UnaryOp::Not | UnaryOp::Plus => {
                    let rendered = Self::emit_expr(inner);
                    if matches!(
                        inner.as_ref(),
                        CodeExpr::Binary { .. }
                            | CodeExpr::RawExpr(_)
                            | CodeExpr::Unary {
                                op: UnaryOp::Not | UnaryOp::Plus,
                                ..
                            }
                    ) {
                        format!("{}({rendered})", op.as_str())
                    } else {
                        format!("{}{rendered}", op.as_str())
                    }
                }
            },
            CodeExpr::Binary { left, op, right } => {
                let left_str = Self::emit_binary_left(left, *op);
                let right_str = Self::emit_binary_right(right, *op);
                format!("{left_str} {} {right_str}", op.as_str())
            }
            CodeExpr::Call { func, args } => {
                format!("{func}({})", Self::emit_args(args))
            }
            CodeExpr::MethodCall {
                target,
                method,
                args,
            } => {
                format!(
                    "{}.{}({})",
                    Self::emit_receiver(target),
                    method,
                    Self::emit_args(args)
                )
            }
            CodeExpr::CreateList(args) => {
                format!("CreateList({})", Self::emit_args(args))
            }
            CodeExpr::Vector { x, y, z } => match z {
                Some(z_expr) => format!(
                    "Vector({}, {}, {})",
                    Self::emit_expr(x),
                    Self::emit_expr(y),
                    Self::emit_expr(z_expr)
                ),
                None => format!("Vector({}, {})", Self::emit_expr(x), Self::emit_expr(y)),
            },
            CodeExpr::Quaternion { rx, ry, rz, rw } => format!(
                "Quaternion({}, {}, {}, {})",
                Self::emit_expr(rx),
                Self::emit_expr(ry),
                Self::emit_expr(rz),
                Self::emit_expr(rw)
            ),
            CodeExpr::Color { r, g, b, a } => match a {
                Some(a_expr) => format!(
                    "Color({}, {}, {}, {})",
                    Self::emit_expr(r),
                    Self::emit_expr(g),
                    Self::emit_expr(b),
                    Self::emit_expr(a_expr)
                ),
                None => format!(
                    "Color({}, {}, {})",
                    Self::emit_expr(r),
                    Self::emit_expr(g),
                    Self::emit_expr(b)
                ),
            },
            CodeExpr::Range { start, stop, step } => match (start, step) {
                (None, None) => format!("Range({})", Self::emit_expr(stop)),
                (Some(s), None) => {
                    format!("Range({}, {})", Self::emit_expr(s), Self::emit_expr(stop))
                }
                (Some(s), Some(st)) => format!(
                    "Range({}, {}, {})",
                    Self::emit_expr(s),
                    Self::emit_expr(stop),
                    Self::emit_expr(st)
                ),
                (None, Some(st)) => format!(
                    "Range(0, {}, {})",
                    Self::emit_expr(stop),
                    Self::emit_expr(st)
                ),
            },
            CodeExpr::RawExpr(raw) => raw.clone(),
        }
    }

    /// 将左值发射为 `.code` 目标表达式文本
    pub fn emit_lvalue(lvalue: &CodeLValue) -> String {
        match lvalue {
            CodeLValue::Ident(name) => name.clone(),
            CodeLValue::Member { base, field } => {
                format!("{}.{}", Self::emit_lvalue(base), field)
            }
            CodeLValue::Index { base, key } => {
                format!("{}[{}]", Self::emit_lvalue(base), Self::emit_expr(key))
            }
            CodeLValue::Raw(raw) => raw.clone(),
        }
    }

    fn write_stmt(formatter: &mut CodeFormatter, stmt: &CodeStmt) {
        match stmt {
            CodeStmt::Label(LabelDef { name, body }) => {
                formatter.write_line(&format!("{name}:"));
                formatter.indent();
                for inner in body {
                    Self::write_stmt(formatter, inner);
                }
                formatter.dedent();
            }
            CodeStmt::Assign { target, op, value } => {
                formatter.write_line(&format!(
                    "{} {} {}",
                    Self::emit_lvalue(target),
                    op.as_str(),
                    Self::emit_expr(value)
                ));
            }
            CodeStmt::ExprStmt(expr) => {
                formatter.write_line(&Self::emit_expr(expr));
            }
            CodeStmt::If {
                cond,
                then_body,
                elseifs,
                else_body,
            } => {
                formatter.write_line(&format!("if {}", Self::emit_expr(cond)));
                Self::write_block(formatter, then_body);
                for (ei_cond, ei_body) in elseifs {
                    formatter.write_line(&format!("elseif {}", Self::emit_expr(ei_cond)));
                    Self::write_block(formatter, ei_body);
                }
                if let Some(eb) = else_body {
                    formatter.write_line("else");
                    Self::write_block(formatter, eb);
                }
            }
            CodeStmt::While { cond, body } => {
                formatter.write_line(&format!("while {}", Self::emit_expr(cond)));
                Self::write_block(formatter, body);
            }
            CodeStmt::For { var, iter, body } => {
                formatter.write_line(&format!("for {} in {}", var, Self::emit_expr(iter)));
                Self::write_block(formatter, body);
            }
            CodeStmt::Break => {
                formatter.write_line("break");
            }
            CodeStmt::Return(expr_opt) => match expr_opt {
                Some(expr) => formatter.write_line(&format!("return {}", Self::emit_expr(expr))),
                None => formatter.write_line("return"),
            },
            CodeStmt::RawLines(lines) => {
                for entry in lines {
                    for line in entry.split('\n') {
                        let clean = line.trim_end_matches('\r');
                        if clean.trim().is_empty() {
                            formatter.write_blank_line();
                        } else {
                            formatter.write_line(clean);
                        }
                    }
                }
            }
            CodeStmt::Comment(text) => {
                for line in text.split('\n') {
                    let clean = line.trim_end_matches('\r');
                    if clean.is_empty() {
                        formatter.write_line("#");
                    } else {
                        formatter.write_line(&format!("# {clean}"));
                    }
                }
            }
            CodeStmt::BlankLine => {
                formatter.write_blank_line();
            }
        }
    }

    fn write_block(formatter: &mut CodeFormatter, stmts: &[CodeStmt]) {
        formatter.indent();
        for stmt in stmts {
            Self::write_stmt(formatter, stmt);
        }
        formatter.dedent();
    }

    fn emit_args(args: &[CallArg]) -> String {
        args.iter()
            .map(|arg| match arg {
                CallArg::Positional(expr) => Self::emit_expr(expr),
                CallArg::Named(name, expr) => format!("{name}={}", Self::emit_expr(expr)),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn emit_receiver(expr: &CodeExpr) -> String {
        let rendered = Self::emit_expr(expr);
        match expr {
            CodeExpr::Binary { .. }
            | CodeExpr::RawExpr(_)
            | CodeExpr::Unary {
                op: UnaryOp::Not | UnaryOp::Plus,
                ..
            } => format!("({rendered})"),
            _ => rendered,
        }
    }

    fn emit_binary_left(left: &CodeExpr, parent_op: BinaryOp) -> String {
        let rendered = Self::emit_expr(left);
        match left {
            CodeExpr::RawExpr(_) => format!("({rendered})"),
            CodeExpr::Unary {
                op: UnaryOp::Not | UnaryOp::Plus,
                ..
            } if parent_op == BinaryOp::Pow => format!("({rendered})"),
            CodeExpr::Binary { op: left_op, .. }
                if left_op.precedence() < parent_op.precedence()
                    || (parent_op == BinaryOp::Pow && *left_op == BinaryOp::Pow) =>
            {
                format!("({rendered})")
            }
            _ => rendered,
        }
    }

    fn emit_binary_right(right: &CodeExpr, parent_op: BinaryOp) -> String {
        let rendered = Self::emit_expr(right);
        match right {
            CodeExpr::RawExpr(_) => format!("({rendered})"),
            CodeExpr::Unary {
                op: UnaryOp::Not | UnaryOp::Plus,
                ..
            } if parent_op == BinaryOp::Pow => format!("({rendered})"),
            CodeExpr::Binary { op: right_op, .. } => {
                let is_same_assoc = *right_op == parent_op
                    && matches!(
                        parent_op,
                        BinaryOp::Pow
                            | BinaryOp::Mul
                            | BinaryOp::And
                            | BinaryOp::Or
                            | BinaryOp::Xor
                            | BinaryOp::ShortAnd
                            | BinaryOp::ShortOr
                    );
                let needs_parens = right_op.precedence() < parent_op.precedence()
                    || (right_op.precedence() == parent_op.precedence() && !is_same_assoc);
                if needs_parens {
                    format!("({rendered})")
                } else {
                    rendered
                }
            }
            _ => rendered,
        }
    }

    fn format_number(n: f64) -> String {
        if !n.is_finite() {
            return "null".to_string();
        }
        if n == 0.0 {
            return "0".to_string();
        }
        if n < 0.0 {
            return format!("(-{})", Self::format_positive_number(-n));
        }
        Self::format_positive_number(n)
    }

    fn format_positive_number(n: f64) -> String {
        if n.fract() == 0.0 && n < 1e15 {
            format!("{}", n as u64)
        } else {
            n.to_string()
        }
    }

    fn escape_string(s: &str) -> String {
        let mut out = String::with_capacity(s.len() + 2);
        out.push('"');
        for ch in s.chars() {
            match ch {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\n' => out.push_str("\\n"),
                '\r' => {}
                '\t' => out.push(' '),
                other => out.push(other),
            }
        }
        out.push('"');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code_gen::ast::AssignOp;

    #[test]
    fn test_top_level_mixing_and_no_auto_result_null() {
        let module = CodeModule::new(vec![
            CodeStmt::Comment("top comment".to_string()),
            CodeStmt::Assign {
                target: CodeLValue::ident("thread"),
                op: AssignOp::Assign,
                value: CodeExpr::call("CreateThread", vec![CallArg::pos(CodeExpr::string("init"))]),
            },
            CodeStmt::Label(LabelDef::new(
                "init",
                vec![CodeStmt::ExprStmt(CodeExpr::call(
                    "Log",
                    vec![CallArg::pos(CodeExpr::string("Mission initialized"))],
                ))],
            )),
            CodeStmt::Label(LabelDef::new("empty_label", vec![])),
        ]);

        let code = CodeEmitter::emit(&module);
        assert_eq!(
            code,
            "# top comment\nthread = CreateThread(\"init\")\ninit:\n\tLog(\"Mission initialized\")\nempty_label:\n"
        );
        assert!(!code.contains("_result = null"));
    }

    #[test]
    fn test_recursive_nested_labels_and_listener() {
        let module = CodeModule::new(vec![
            CodeStmt::Assign {
                target: CodeLValue::ident("thread"),
                op: AssignOp::Assign,
                value: CodeExpr::call("CreateThread", vec![CallArg::pos(CodeExpr::string("m1"))]),
            },
            CodeStmt::Label(LabelDef::new(
                "m1",
                vec![
                    CodeStmt::Assign {
                        target: CodeLValue::ident("listener"),
                        op: AssignOp::Assign,
                        value: CodeExpr::call(
                            "CreateListener",
                            vec![
                                CallArg::pos(CodeExpr::string("l")),
                                CallArg::named("waittime", CodeExpr::Number(5.0)),
                            ],
                        ),
                    },
                    CodeStmt::Label(LabelDef::new(
                        "l",
                        vec![
                            CodeStmt::If {
                                cond: CodeExpr::binary(
                                    CodeExpr::ident("timer"),
                                    BinaryOp::Eq,
                                    CodeExpr::Null,
                                ),
                                then_body: vec![CodeStmt::Assign {
                                    target: CodeLValue::ident("timer"),
                                    op: AssignOp::Assign,
                                    value: CodeExpr::Number(0.0),
                                }],
                                elseifs: vec![],
                                else_body: None,
                            },
                            CodeStmt::Assign {
                                target: CodeLValue::ident("timer"),
                                op: AssignOp::AddAssign,
                                value: CodeExpr::ident("_timediff"),
                            },
                            CodeStmt::If {
                                cond: CodeExpr::binary(
                                    CodeExpr::ident("timer"),
                                    BinaryOp::Ge,
                                    CodeExpr::ident("waittime"),
                                ),
                                then_body: vec![CodeStmt::ExprStmt(
                                    CodeExpr::ident("thread").method_call(
                                        "Goto",
                                        vec![CallArg::pos(CodeExpr::string("m2"))],
                                    ),
                                )],
                                elseifs: vec![],
                                else_body: None,
                            },
                        ],
                    )),
                ],
            )),
            CodeStmt::Label(LabelDef::new(
                "m2",
                vec![CodeStmt::ExprStmt(CodeExpr::call(
                    "Log",
                    vec![CallArg::pos(CodeExpr::string("done"))],
                ))],
            )),
        ]);

        let expected = "\
thread = CreateThread(\"m1\")
m1:
\tlistener = CreateListener(\"l\", waittime=5)
\tl:
\t\tif timer == null
\t\t\ttimer = 0
\t\ttimer += _timediff
\t\tif timer >= waittime
\t\t\tthread.Goto(\"m2\")
m2:
\tLog(\"done\")
";
        assert_eq!(CodeEmitter::emit(&module), expected);
    }

    #[test]
    fn test_all_14_operator_levels_and_minimal_parens() {
        let pow = CodeExpr::binary(CodeExpr::ident("a"), BinaryOp::Pow, CodeExpr::ident("b"));
        assert_eq!(CodeEmitter::emit_expr(&pow), "a ** b");

        // 左结合 pow 需括号，右结合 pow 不需括号
        let pow_left = CodeExpr::binary(
            CodeExpr::binary(CodeExpr::ident("a"), BinaryOp::Pow, CodeExpr::ident("b")),
            BinaryOp::Pow,
            CodeExpr::ident("c"),
        );
        assert_eq!(CodeEmitter::emit_expr(&pow_left), "(a ** b) ** c");

        let pow_right = CodeExpr::binary(
            CodeExpr::ident("a"),
            BinaryOp::Pow,
            CodeExpr::binary(CodeExpr::ident("b"), BinaryOp::Pow, CodeExpr::ident("c")),
        );
        assert_eq!(CodeEmitter::emit_expr(&pow_right), "a ** b ** c");

        // 乘除整除取模与加减优先级
        let arith = CodeExpr::binary(
            CodeExpr::binary(CodeExpr::ident("a"), BinaryOp::Add, CodeExpr::ident("b")),
            BinaryOp::FloorDiv,
            CodeExpr::binary(CodeExpr::ident("c"), BinaryOp::Mod, CodeExpr::ident("d")),
        );
        assert_eq!(CodeEmitter::emit_expr(&arith), "(a + b) // (c % d)");

        let mul_div = CodeExpr::binary(
            CodeExpr::ident("a"),
            BinaryOp::Sub,
            CodeExpr::binary(
                CodeExpr::binary(CodeExpr::ident("b"), BinaryOp::Mul, CodeExpr::ident("c")),
                BinaryOp::Div,
                CodeExpr::ident("d"),
            ),
        );
        assert_eq!(CodeEmitter::emit_expr(&mul_div), "a - b * c / d");

        // 右侧同级非结合减法保留括号
        let sub_right = CodeExpr::binary(
            CodeExpr::ident("a"),
            BinaryOp::Sub,
            CodeExpr::binary(CodeExpr::ident("b"), BinaryOp::Sub, CodeExpr::ident("c")),
        );
        assert_eq!(CodeEmitter::emit_expr(&sub_right), "a - (b - c)");

        // in、比较、相等、& ^ | && ||
        let logic = CodeExpr::binary(
            CodeExpr::binary(
                CodeExpr::binary(
                    CodeExpr::ident("x"),
                    BinaryOp::In,
                    CodeExpr::ident("items"),
                ),
                BinaryOp::And,
                CodeExpr::binary(
                    CodeExpr::binary(CodeExpr::ident("a"), BinaryOp::Lt, CodeExpr::ident("b")),
                    BinaryOp::Xor,
                    CodeExpr::binary(CodeExpr::ident("c"), BinaryOp::Ge, CodeExpr::ident("d")),
                ),
            ),
            BinaryOp::ShortOr,
            CodeExpr::binary(
                CodeExpr::binary(CodeExpr::ident("e"), BinaryOp::Le, CodeExpr::ident("f")),
                BinaryOp::ShortAnd,
                CodeExpr::binary(
                    CodeExpr::binary(CodeExpr::ident("g"), BinaryOp::Gt, CodeExpr::ident("h")),
                    BinaryOp::Or,
                    CodeExpr::binary(
                        CodeExpr::binary(CodeExpr::ident("i"), BinaryOp::Eq, CodeExpr::ident("j")),
                        BinaryOp::And,
                        CodeExpr::binary(CodeExpr::ident("k"), BinaryOp::Ne, CodeExpr::ident("l")),
                    ),
                ),
            ),
        );
        assert_eq!(
            CodeEmitter::emit_expr(&logic),
            "x in items & (a < b ^ c >= d) || e <= f && g > h | i == j & k != l"
        );

        let low_in_high = CodeExpr::binary(
            CodeExpr::binary(
                CodeExpr::binary(CodeExpr::ident("e"), BinaryOp::Le, CodeExpr::ident("f")),
                BinaryOp::ShortAnd,
                CodeExpr::binary(CodeExpr::ident("g"), BinaryOp::Gt, CodeExpr::ident("h")),
            ),
            BinaryOp::Or,
            CodeExpr::binary(CodeExpr::ident("i"), BinaryOp::Eq, CodeExpr::ident("j")),
        );
        assert_eq!(
            CodeEmitter::emit_expr(&low_in_high),
            "(e <= f && g > h) | i == j"
        );
    }

    #[test]
    fn test_assignments_and_lvalues() {
        let stmts = vec![
            CodeStmt::Assign {
                target: CodeLValue::ident("a"),
                op: AssignOp::Assign,
                value: CodeExpr::Number(1.0),
            },
            CodeStmt::Assign {
                target: CodeLValue::ident("list").member("arg1"),
                op: AssignOp::AddAssign,
                value: CodeExpr::Number(2.0),
            },
            CodeStmt::Assign {
                target: CodeLValue::ident("list").index(CodeExpr::string("0")),
                op: AssignOp::SubAssign,
                value: CodeExpr::Number(3.0),
            },
            CodeStmt::Assign {
                target: CodeLValue::ident("m")
                    .member("sub")
                    .index(CodeExpr::ident("i")),
                op: AssignOp::MulAssign,
                value: CodeExpr::Number(4.0),
            },
            CodeStmt::Assign {
                target: CodeLValue::ident("d"),
                op: AssignOp::DivAssign,
                value: CodeExpr::Number(2.0),
            },
        ];
        let code = CodeEmitter::emit(&CodeModule::new(stmts));
        assert_eq!(
            code,
            "a = 1\nlist.arg1 += 2\nlist[\"0\"] -= 3\nm.sub[i] *= 4\nd /= 2\n"
        );
    }

    #[test]
    fn test_mixed_positional_and_named_args() {
        let expr = CodeExpr::ident("chat").method_call(
            "Add",
            vec![
                CallArg::pos(CodeExpr::string("hi")),
                CallArg::pos(CodeExpr::string("Left")),
                CallArg::named("user", CodeExpr::string("Dev")),
                CallArg::named("silent", CodeExpr::Bool(true)),
            ],
        );
        assert_eq!(
            CodeEmitter::emit_expr(&expr),
            "chat.Add(\"hi\", \"Left\", user=\"Dev\", silent=true)"
        );
    }

    #[test]
    fn test_string_escaping_and_utf8() {
        let expr = CodeExpr::string("你好 \"世界\" \\ 换行\r\n回车\r制表\t结束");
        assert_eq!(
            CodeEmitter::emit_expr(&expr),
            "\"你好 \\\"世界\\\" \\\\ 换行\\n回车制表 结束\""
        );
    }

    #[test]
    fn test_unary_negation_and_number_protection() {
        assert_eq!(
            CodeEmitter::emit_expr(&CodeExpr::unary(UnaryOp::Neg, CodeExpr::ident("x"))),
            "(-x)"
        );
        assert_eq!(CodeEmitter::emit_expr(&CodeExpr::Number(-1.0)), "(-1)");
        assert_eq!(
            CodeEmitter::emit_expr(&CodeExpr::Number(-26.6)),
            "(-26.6)"
        );
        assert_eq!(
            CodeEmitter::emit_expr(&CodeExpr::unary(
                UnaryOp::Neg,
                CodeExpr::binary(CodeExpr::ident("a"), BinaryOp::Add, CodeExpr::ident("b"))
            )),
            "(-(a + b))"
        );
        assert_eq!(CodeEmitter::emit_expr(&CodeExpr::Number(-0.0)), "0");
        assert_eq!(CodeEmitter::emit_expr(&CodeExpr::Number(f64::NAN)), "null");
        assert_eq!(
            CodeEmitter::emit_expr(&CodeExpr::unary(
                UnaryOp::Not,
                CodeExpr::binary(CodeExpr::ident("a"), BinaryOp::Eq, CodeExpr::ident("b"))
            )),
            "!(a == b)"
        );
        assert_eq!(
            CodeEmitter::emit_expr(&CodeExpr::unary(UnaryOp::Plus, CodeExpr::ident("x"))),
            "+x"
        );
    }

    #[test]
    fn test_collections_and_constructors_never_emit_bracket_or_brace_literals() {
        let list_expr = CodeExpr::CreateList(vec![
            CallArg::named("x", CodeExpr::Number(1.0)),
            CallArg::pos(CodeExpr::string("tag")),
        ]);
        let vec2 = CodeExpr::Vector {
            x: Box::new(CodeExpr::Number(1.0)),
            y: Box::new(CodeExpr::Number(-2.5)),
            z: None,
        };
        let vec3 = CodeExpr::Vector {
            x: Box::new(CodeExpr::Number(1.0)),
            y: Box::new(CodeExpr::Number(2.0)),
            z: Some(Box::new(CodeExpr::Number(3.0))),
        };
        let quat = CodeExpr::Quaternion {
            rx: Box::new(CodeExpr::Number(0.0)),
            ry: Box::new(CodeExpr::Number(0.0)),
            rz: Box::new(CodeExpr::Number(0.0)),
            rw: Box::new(CodeExpr::Number(1.0)),
        };
        let col3 = CodeExpr::Color {
            r: Box::new(CodeExpr::Number(0.5)),
            g: Box::new(CodeExpr::Number(1.0)),
            b: Box::new(CodeExpr::Number(1.0)),
            a: None,
        };
        let col4 = CodeExpr::Color {
            r: Box::new(CodeExpr::Number(1.0)),
            g: Box::new(CodeExpr::Number(0.0)),
            b: Box::new(CodeExpr::Number(0.0)),
            a: Some(Box::new(CodeExpr::Number(0.5))),
        };
        let r1 = CodeExpr::Range {
            start: None,
            stop: Box::new(CodeExpr::Number(5.0)),
            step: None,
        };
        let r2 = CodeExpr::Range {
            start: Some(Box::new(CodeExpr::Number(5.0))),
            stop: Box::new(CodeExpr::Number(10.0)),
            step: None,
        };
        let r3 = CodeExpr::Range {
            start: Some(Box::new(CodeExpr::Number(0.0))),
            stop: Box::new(CodeExpr::Number(10.0)),
            step: Some(Box::new(CodeExpr::Number(2.0))),
        };
        let r4 = CodeExpr::Range {
            start: None,
            stop: Box::new(CodeExpr::Number(10.0)),
            step: Some(Box::new(CodeExpr::Number(2.0))),
        };

        let rendered = [
            CodeEmitter::emit_expr(&list_expr),
            CodeEmitter::emit_expr(&vec2),
            CodeEmitter::emit_expr(&vec3),
            CodeEmitter::emit_expr(&quat),
            CodeEmitter::emit_expr(&col3),
            CodeEmitter::emit_expr(&col4),
            CodeEmitter::emit_expr(&r1),
            CodeEmitter::emit_expr(&r2),
            CodeEmitter::emit_expr(&r3),
            CodeEmitter::emit_expr(&r4),
        ];

        assert_eq!(rendered[0], "CreateList(x=1, \"tag\")");
        assert_eq!(rendered[1], "Vector(1, (-2.5))");
        assert_eq!(rendered[2], "Vector(1, 2, 3)");
        assert_eq!(rendered[3], "Quaternion(0, 0, 0, 1)");
        assert_eq!(rendered[4], "Color(0.5, 1, 1)");
        assert_eq!(rendered[5], "Color(1, 0, 0, 0.5)");
        assert_eq!(rendered[6], "Range(5)");
        assert_eq!(rendered[7], "Range(5, 10)");
        assert_eq!(rendered[8], "Range(0, 10, 2)");
        assert_eq!(rendered[9], "Range(0, 10, 2)");

        for item in &rendered {
            assert!(!item.contains('['));
            assert!(!item.contains('{'));
        }
    }

    #[test]
    fn test_control_flow_comments_and_raw_escapes() {
        let module = CodeModule::new(vec![
            CodeStmt::Comment("line1\n\nline3".to_string()),
            CodeStmt::If {
                cond: CodeExpr::binary(CodeExpr::ident("x"), BinaryOp::Eq, CodeExpr::Number(0.0)),
                then_body: vec![CodeStmt::ExprStmt(CodeExpr::call(
                    "Log",
                    vec![CallArg::pos(CodeExpr::string("zero"))],
                ))],
                elseifs: vec![(
                    CodeExpr::binary(CodeExpr::ident("x"), BinaryOp::Lt, CodeExpr::Number(0.0)),
                    vec![CodeStmt::Return(Some(CodeExpr::RawExpr(
                        "_state.DayTime".to_string(),
                    )))],
                )],
                else_body: Some(vec![CodeStmt::Return(None)]),
            },
            CodeStmt::While {
                cond: CodeExpr::binary(CodeExpr::ident("i"), BinaryOp::Ge, CodeExpr::Number(0.0)),
                body: vec![
                    CodeStmt::If {
                        cond: CodeExpr::binary(
                            CodeExpr::ident("i"),
                            BinaryOp::Eq,
                            CodeExpr::Number(3.0),
                        ),
                        then_body: vec![CodeStmt::Break],
                        elseifs: vec![],
                        else_body: None,
                    },
                    CodeStmt::Assign {
                        target: CodeLValue::ident("i"),
                        op: AssignOp::SubAssign,
                        value: CodeExpr::Number(1.0),
                    },
                ],
            },
            CodeStmt::For {
                var: "k".to_string(),
                iter: CodeExpr::Range {
                    start: Some(Box::new(CodeExpr::Number(1.0))),
                    stop: Box::new(CodeExpr::Number(4.0)),
                    step: None,
                },
                body: vec![CodeStmt::RawLines(vec![
                    "Log(k)\n\n# raw comment".to_string(),
                ])],
            },
        ]);

        let code = CodeEmitter::emit(&module);
        let expected = "\
# line1
#
# line3
if x == 0
\tLog(\"zero\")
elseif x < 0
\treturn _state.DayTime
else
\treturn
while i >= 0
\tif i == 3
\t\tbreak
\ti -= 1
for k in Range(1, 4)
\tLog(k)

\t# raw comment
";
        assert_eq!(code, expected);
        assert!(!code.contains("if ("));
        assert!(!code.contains("while ("));
        assert!(!code.contains("elseif ("));
        assert!(!code.contains("// "));
    }

    #[test]
    fn test_receiver_parentheses_for_binary_and_not() {
        let indexed = CodeExpr::binary(CodeExpr::ident("a"), BinaryOp::Add, CodeExpr::ident("b"))
            .index(CodeExpr::Number(0.0));
        assert_eq!(CodeEmitter::emit_expr(&indexed), "(a + b)[0]");

        let member_not =
            CodeExpr::unary(UnaryOp::Not, CodeExpr::ident("flag")).member("ToString");
        assert_eq!(CodeEmitter::emit_expr(&member_not), "(!flag).ToString");
    }

    #[test]
    fn test_testmission_equivalent_emission() {
        let cp1 = LabelDef::new(
            "cp1",
            vec![
                CodeStmt::Assign {
                    target: CodeLValue::ident("area"),
                    op: AssignOp::Assign,
                    value: CodeExpr::call(
                        "CreateArea",
                        vec![
                            CallArg::named("type", CodeExpr::string("sphere")),
                            CallArg::named("stage", CodeExpr::string("Residence")),
                            CallArg::named("x", CodeExpr::Number(-26.6)),
                            CallArg::named("y", CodeExpr::Number(-0.1)),
                            CallArg::named("z", CodeExpr::Number(-120.0)),
                            CallArg::named("r", CodeExpr::Number(1.6)),
                            CallArg::named("compass", CodeExpr::Bool(false)),
                        ],
                    ),
                },
                CodeStmt::Assign {
                    target: CodeLValue::ident("zone"),
                    op: AssignOp::Assign,
                    value: CodeExpr::call("CreateZone", vec![CallArg::pos(CodeExpr::ident("area"))]),
                },
                CodeStmt::ExprStmt(CodeExpr::ident("missionpanel").method_call(
                    "SetVisible",
                    vec![CallArg::pos(CodeExpr::Bool(true))],
                )),
                CodeStmt::ExprStmt(CodeExpr::ident("missionpanel").method_call(
                    "SetText",
                    vec![CallArg::pos(CodeExpr::string("Flash your front and back"))],
                )),
                CodeStmt::ExprStmt(CodeExpr::ident("missionpanel").method_call(
                    "SetGaugeVisible",
                    vec![CallArg::pos(CodeExpr::Bool(true))],
                )),
                CodeStmt::Assign {
                    target: CodeLValue::ident("condition"),
                    op: AssignOp::Assign,
                    value: CodeExpr::call(
                        "CreateCondition",
                        vec![CallArg::pos(CodeExpr::string(
                            "[Exposed_Front,Exposed_Hip,!Exposed_All]",
                        ))],
                    ),
                },
                CodeStmt::Assign {
                    target: CodeLValue::ident("listener"),
                    op: AssignOp::Assign,
                    value: CodeExpr::call(
                        "CreateListenerLocal",
                        vec![
                            CallArg::pos(CodeExpr::string("generic_listener")),
                            CallArg::named("nextcheckpoint", CodeExpr::string("cp1b")),
                            CallArg::named("maxduration", CodeExpr::Number(5.0)),
                            CallArg::named("panelmode", CodeExpr::Number(2.0)),
                        ],
                    ),
                },
            ],
        );

        let cp1b = LabelDef::new(
            "cp1b",
            vec![
                CodeStmt::ExprStmt(CodeExpr::call(
                    "ShowBlackscreen",
                    vec![
                        CallArg::named("fadein", CodeExpr::Number(0.2)),
                        CallArg::named("duration", CodeExpr::Number(1.1)),
                        CallArg::named("fadeout", CodeExpr::Number(0.2)),
                    ],
                )),
                CodeStmt::ExprStmt(CodeExpr::ident("subtitles").method_call("Clear", vec![])),
                CodeStmt::ExprStmt(CodeExpr::ident("subtitles").method_call(
                    "Add",
                    vec![
                        CallArg::named("text", CodeExpr::string("Click")),
                        CallArg::named("delay", CodeExpr::Number(0.5)),
                        CallArg::named("fadein", CodeExpr::Number(0.0)),
                        CallArg::named("duration", CodeExpr::Number(0.75)),
                        CallArg::named("fadeout", CodeExpr::Number(0.1)),
                    ],
                )),
                CodeStmt::Assign {
                    target: CodeLValue::ident("listener"),
                    op: AssignOp::Assign,
                    value: CodeExpr::call(
                        "CreateListener",
                        vec![
                            CallArg::pos(CodeExpr::string("wait_listener")),
                            CallArg::named("duration", CodeExpr::Number(0.5)),
                            CallArg::named("thread", CodeExpr::ident("thread")),
                            CallArg::named("nextcheckpoint", CodeExpr::string("cp2")),
                            CallArg::named("zone", CodeExpr::ident("lastzone")),
                        ],
                    ),
                },
            ],
        );

        let cp2 = LabelDef::new(
            "cp2",
            vec![
                CodeStmt::ExprStmt(CodeExpr::call(
                    "DropItem",
                    vec![
                        CallArg::named("itemtype", CodeExpr::string("Coat")),
                        CallArg::named("stage", CodeExpr::string("Residence")),
                        CallArg::named("x", CodeExpr::Number(-26.6)),
                        CallArg::named("y", CodeExpr::Number(-0.1)),
                        CallArg::named("z", CodeExpr::Number(-120.0)),
                    ],
                )),
                CodeStmt::ExprStmt(CodeExpr::call(
                    "LockHandcuffs",
                    vec![
                        CallArg::named("handcuffstype", CodeExpr::string("KeyHandcuff")),
                        CallArg::named("attachtoobject", CodeExpr::Bool(false)),
                    ],
                )),
                CodeStmt::ExprStmt(CodeExpr::call(
                    "PlaySoundEffect",
                    vec![CallArg::pos(CodeExpr::string("Unlock"))],
                )),
                CodeStmt::Assign {
                    target: CodeLValue::ident("r"),
                    op: AssignOp::Assign,
                    value: CodeExpr::call(
                        "RandomInt",
                        vec![CallArg::pos(CodeExpr::Number(2.0))],
                    ),
                },
                CodeStmt::If {
                    cond: CodeExpr::binary(CodeExpr::ident("r"), BinaryOp::Eq, CodeExpr::Number(0.0)),
                    then_body: vec![CodeStmt::Assign {
                        target: CodeLValue::ident("position"),
                        op: AssignOp::Assign,
                        value: CodeExpr::CreateList(vec![
                            CallArg::named("stage", CodeExpr::string("Residence")),
                            CallArg::named("x", CodeExpr::Number(-26.6)),
                            CallArg::named("y", CodeExpr::Number(-0.1)),
                            CallArg::named("z", CodeExpr::Number(-110.0)),
                        ]),
                    }],
                    elseifs: vec![],
                    else_body: Some(vec![CodeStmt::Assign {
                        target: CodeLValue::ident("position"),
                        op: AssignOp::Assign,
                        value: CodeExpr::CreateList(vec![
                            CallArg::named("stage", CodeExpr::string("Residence")),
                            CallArg::named("x", CodeExpr::Number(-18.21)),
                            CallArg::named("y", CodeExpr::Number(-0.09)),
                            CallArg::named("z", CodeExpr::Number(-123.92)),
                        ]),
                    }]),
                },
                CodeStmt::Assign {
                    target: CodeLValue::ident("parameters"),
                    op: AssignOp::Assign,
                    value: CodeExpr::CreateList(vec![
                        CallArg::named("zone", CodeExpr::ident("zone")),
                        CallArg::named("position", CodeExpr::ident("position")),
                    ]),
                },
                CodeStmt::Assign {
                    target: CodeLValue::ident("listener"),
                    op: AssignOp::Assign,
                    value: CodeExpr::call(
                        "CreateListenerLocal",
                        vec![
                            CallArg::pos(CodeExpr::string("generic_travellistener")),
                            CallArg::named("nextcheckpoint", CodeExpr::string("cp3")),
                            CallArg::named("nextparameters", CodeExpr::ident("parameters")),
                        ],
                    ),
                },
            ],
        );

        let cp3 = LabelDef::new(
            "cp3",
            vec![
                CodeStmt::ExprStmt(CodeExpr::call("UnlockHandcuffs", vec![])),
                CodeStmt::ExprStmt(CodeExpr::call(
                    "CollectItem",
                    vec![CallArg::named("itemtype", CodeExpr::string("HandcuffKey"))],
                )),
                CodeStmt::Assign {
                    target: CodeLValue::ident("zone"),
                    op: AssignOp::Assign,
                    value: CodeExpr::ident("parameters").member("zone"),
                },
                CodeStmt::ExprStmt(CodeExpr::ident("missionpanel").method_call(
                    "SetText",
                    vec![CallArg::pos(CodeExpr::string("Place a dildo"))],
                )),
                CodeStmt::Assign {
                    target: CodeLValue::ident("condition"),
                    op: AssignOp::Assign,
                    value: CodeExpr::call(
                        "CreateCondition",
                        vec![CallArg::pos(CodeExpr::string("Item_Dildo>0"))],
                    ),
                },
                CodeStmt::Assign {
                    target: CodeLValue::ident("listener"),
                    op: AssignOp::Assign,
                    value: CodeExpr::call(
                        "CreateListenerLocal",
                        vec![
                            CallArg::pos(CodeExpr::string("generic_listener")),
                            CallArg::named("nextcheckpoint", CodeExpr::string("cp4")),
                            CallArg::named("nextparameters", CodeExpr::ident("parameters")),
                        ],
                    ),
                },
            ],
        );

        let cp4 = LabelDef::new(
            "cp4",
            vec![
                CodeStmt::Assign {
                    target: CodeLValue::ident("position"),
                    op: AssignOp::Assign,
                    value: CodeExpr::ident("parameters").member("position"),
                },
                CodeStmt::ExprStmt(CodeExpr::call(
                    "DropItem",
                    vec![
                        CallArg::named("itemtype", CodeExpr::string("DildoFloor")),
                        CallArg::named("stage", CodeExpr::ident("position").member("stage")),
                        CallArg::named("x", CodeExpr::ident("position").member("x")),
                        CallArg::named("y", CodeExpr::ident("position").member("y")),
                        CallArg::named("z", CodeExpr::ident("position").member("z")),
                        CallArg::named("compass", CodeExpr::Bool(false)),
                    ],
                )),
                CodeStmt::Assign {
                    target: CodeLValue::ident("listener"),
                    op: AssignOp::Assign,
                    value: CodeExpr::call(
                        "CreateListenerLocal",
                        vec![
                            CallArg::pos(CodeExpr::string("generic_listener")),
                            CallArg::named("nextcheckpoint", CodeExpr::string("cp5")),
                            CallArg::named("maxduration", CodeExpr::Number(6.0)),
                        ],
                    ),
                },
            ],
        );

        let cp5 = LabelDef::new(
            "cp5",
            vec![
                CodeStmt::ExprStmt(CodeExpr::ident("missionpanel").method_call(
                    "SetVisible",
                    vec![CallArg::pos(CodeExpr::Bool(false))],
                )),
                CodeStmt::Assign {
                    target: CodeLValue::ident("lastzone"),
                    op: AssignOp::Assign,
                    value: CodeExpr::Null,
                },
            ],
        );

        let module = CodeModule::new(vec![
            CodeStmt::Comment("创建任务主线程".to_string()),
            CodeStmt::Assign {
                target: CodeLValue::ident("testmission"),
                op: AssignOp::Assign,
                value: CodeExpr::call(
                    "CreateThread",
                    vec![CallArg::pos(CodeExpr::string("testmission"))],
                ),
            },
            CodeStmt::Label(LabelDef::new(
                "testmission",
                vec![
                    CodeStmt::Assign {
                        target: CodeLValue::ident("thread"),
                        op: AssignOp::Assign,
                        value: CodeExpr::ident("_this"),
                    },
                    CodeStmt::Assign {
                        target: CodeLValue::ident("missionpanel"),
                        op: AssignOp::Assign,
                        value: CodeExpr::call("CreateMissionPanel", vec![]),
                    },
                    CodeStmt::Assign {
                        target: CodeLValue::ident("subtitles"),
                        op: AssignOp::Assign,
                        value: CodeExpr::call("CreateText", vec![]),
                    },
                    CodeStmt::ExprStmt(CodeExpr::ident("subtitles").method_call(
                        "SetSize",
                        vec![CallArg::pos(CodeExpr::Number(50.0))],
                    )),
                    CodeStmt::ExprStmt(CodeExpr::ident("subtitles").method_call(
                        "SetAnchor",
                        vec![
                            CallArg::pos(CodeExpr::Number(0.5)),
                            CallArg::pos(CodeExpr::Number(0.4)),
                        ],
                    )),
                    CodeStmt::ExprStmt(CodeExpr::ident("subtitles").method_call(
                        "SetFace",
                        vec![CallArg::named("dilate", CodeExpr::Number(0.2))],
                    )),
                    CodeStmt::ExprStmt(CodeExpr::ident("subtitles").method_call(
                        "SetOutline",
                        vec![CallArg::named("width", CodeExpr::Number(0.2))],
                    )),
                    CodeStmt::ExprStmt(CodeExpr::ident("subtitles").method_call(
                        "SetFrontLayer",
                        vec![CallArg::pos(CodeExpr::Bool(true))],
                    )),
                    CodeStmt::ExprStmt(CodeExpr::ident("thread").method_call(
                        "Goto",
                        vec![CallArg::pos(CodeExpr::string("cp1"))],
                    )),
                    CodeStmt::Assign {
                        target: CodeLValue::ident("resetthread"),
                        op: AssignOp::Assign,
                        value: CodeExpr::call(
                            "CreateListener",
                            vec![CallArg::pos(CodeExpr::string("reset"))],
                        ),
                    },
                    CodeStmt::Label(LabelDef::new(
                        "reset",
                        vec![CodeStmt::If {
                            cond: CodeExpr::binary(
                                CodeExpr::ident("_stagechanged"),
                                BinaryOp::And,
                                CodeExpr::binary(
                                    CodeExpr::ident("_state")
                                        .member("Position")
                                        .member("stage"),
                                    BinaryOp::Eq,
                                    CodeExpr::string("Apart"),
                                ),
                            ),
                            then_body: vec![CodeStmt::ExprStmt(
                                CodeExpr::ident("thread").method_call(
                                    "Goto",
                                    vec![CallArg::pos(CodeExpr::string("cp1"))],
                                ),
                            )],
                            elseifs: vec![],
                            else_body: None,
                        }],
                    )),
                    CodeStmt::Label(cp1),
                    CodeStmt::Label(cp1b),
                    CodeStmt::Label(cp2),
                    CodeStmt::Label(cp3),
                    CodeStmt::Label(cp4),
                    CodeStmt::Label(cp5),
                ],
            )),
        ]);

        let code = CodeEmitter::emit(&module);
        let expected = "\
# 创建任务主线程
testmission = CreateThread(\"testmission\")
testmission:
\tthread = _this
\tmissionpanel = CreateMissionPanel()
\tsubtitles = CreateText()
\tsubtitles.SetSize(50)
\tsubtitles.SetAnchor(0.5, 0.4)
\tsubtitles.SetFace(dilate=0.2)
\tsubtitles.SetOutline(width=0.2)
\tsubtitles.SetFrontLayer(true)
\tthread.Goto(\"cp1\")
\tresetthread = CreateListener(\"reset\")
\treset:
\t\tif _stagechanged & _state.Position.stage == \"Apart\"
\t\t\tthread.Goto(\"cp1\")
\tcp1:
\t\tarea = CreateArea(type=\"sphere\", stage=\"Residence\", x=(-26.6), y=(-0.1), z=(-120), r=1.6, compass=false)
\t\tzone = CreateZone(area)
\t\tmissionpanel.SetVisible(true)
\t\tmissionpanel.SetText(\"Flash your front and back\")
\t\tmissionpanel.SetGaugeVisible(true)
\t\tcondition = CreateCondition(\"[Exposed_Front,Exposed_Hip,!Exposed_All]\")
\t\tlistener = CreateListenerLocal(\"generic_listener\", nextcheckpoint=\"cp1b\", maxduration=5, panelmode=2)
\tcp1b:
\t\tShowBlackscreen(fadein=0.2, duration=1.1, fadeout=0.2)
\t\tsubtitles.Clear()
\t\tsubtitles.Add(text=\"Click\", delay=0.5, fadein=0, duration=0.75, fadeout=0.1)
\t\tlistener = CreateListener(\"wait_listener\", duration=0.5, thread=thread, nextcheckpoint=\"cp2\", zone=lastzone)
\tcp2:
\t\tDropItem(itemtype=\"Coat\", stage=\"Residence\", x=(-26.6), y=(-0.1), z=(-120))
\t\tLockHandcuffs(handcuffstype=\"KeyHandcuff\", attachtoobject=false)
\t\tPlaySoundEffect(\"Unlock\")
\t\tr = RandomInt(2)
\t\tif r == 0
\t\t\tposition = CreateList(stage=\"Residence\", x=(-26.6), y=(-0.1), z=(-110))
\t\telse
\t\t\tposition = CreateList(stage=\"Residence\", x=(-18.21), y=(-0.09), z=(-123.92))
\t\tparameters = CreateList(zone=zone, position=position)
\t\tlistener = CreateListenerLocal(\"generic_travellistener\", nextcheckpoint=\"cp3\", nextparameters=parameters)
\tcp3:
\t\tUnlockHandcuffs()
\t\tCollectItem(itemtype=\"HandcuffKey\")
\t\tzone = parameters.zone
\t\tmissionpanel.SetText(\"Place a dildo\")
\t\tcondition = CreateCondition(\"Item_Dildo>0\")
\t\tlistener = CreateListenerLocal(\"generic_listener\", nextcheckpoint=\"cp4\", nextparameters=parameters)
\tcp4:
\t\tposition = parameters.position
\t\tDropItem(itemtype=\"DildoFloor\", stage=position.stage, x=position.x, y=position.y, z=position.z, compass=false)
\t\tlistener = CreateListenerLocal(\"generic_listener\", nextcheckpoint=\"cp5\", maxduration=6)
\tcp5:
\t\tmissionpanel.SetVisible(false)
\t\tlastzone = null
";
        assert_eq!(code, expected);
        assert!(!code.contains("_result = null"));
        assert!(!code.contains("= ["));
        assert!(!code.contains("= {"));
        assert!(!code.contains("// "));
    }

    #[test]
    fn test_p1_1_right_binary_same_level_different_op_and_add() {
        let mul_floor = CodeExpr::binary(
            CodeExpr::Number(2.0),
            BinaryOp::Mul,
            CodeExpr::binary(CodeExpr::Number(3.0), BinaryOp::FloorDiv, CodeExpr::Number(2.0)),
        );
        assert_eq!(CodeEmitter::emit_expr(&mul_floor), "2 * (3 // 2)");

        let mul_mod = CodeExpr::binary(
            CodeExpr::ident("a"),
            BinaryOp::Mul,
            CodeExpr::binary(CodeExpr::ident("b"), BinaryOp::Mod, CodeExpr::ident("c")),
        );
        assert_eq!(CodeEmitter::emit_expr(&mul_mod), "a * (b % c)");

        let mul_div = CodeExpr::binary(
            CodeExpr::ident("a"),
            BinaryOp::Mul,
            CodeExpr::binary(CodeExpr::ident("b"), BinaryOp::Div, CodeExpr::ident("c")),
        );
        assert_eq!(CodeEmitter::emit_expr(&mul_div), "a * (b / c)");

        let str_sub = CodeExpr::binary(
            CodeExpr::string("v="),
            BinaryOp::Add,
            CodeExpr::binary(CodeExpr::Number(5.0), BinaryOp::Sub, CodeExpr::Number(2.0)),
        );
        assert_eq!(CodeEmitter::emit_expr(&str_sub), "\"v=\" + (5 - 2)");

        let str_add = CodeExpr::binary(
            CodeExpr::string("s"),
            BinaryOp::Add,
            CodeExpr::binary(CodeExpr::Number(1.0), BinaryOp::Add, CodeExpr::Number(2.0)),
        );
        assert_eq!(CodeEmitter::emit_expr(&str_add), "\"s\" + (1 + 2)");
    }

    #[test]
    fn test_p1_2_raw_expr_parentheses_protection() {
        let raw_mul = CodeExpr::binary(
            CodeExpr::RawExpr("a + b".to_string()),
            BinaryOp::Mul,
            CodeExpr::ident("c"),
        );
        assert_eq!(CodeEmitter::emit_expr(&raw_mul), "(a + b) * c");

        let right_raw = CodeExpr::binary(
            CodeExpr::ident("c"),
            BinaryOp::Mul,
            CodeExpr::RawExpr("a + b".to_string()),
        );
        assert_eq!(CodeEmitter::emit_expr(&right_raw), "c * (a + b)");

        let raw_not = CodeExpr::unary(UnaryOp::Not, CodeExpr::RawExpr("a == b".to_string()));
        assert_eq!(CodeEmitter::emit_expr(&raw_not), "!(a == b)");

        let raw_neg = CodeExpr::unary(UnaryOp::Neg, CodeExpr::RawExpr("a + b".to_string()));
        assert_eq!(CodeEmitter::emit_expr(&raw_neg), "(-(a + b))");

        let raw_member = CodeExpr::RawExpr("a + b".to_string()).member("x");
        assert_eq!(CodeEmitter::emit_expr(&raw_member), "(a + b).x");

        let raw_index = CodeExpr::RawExpr("a + b".to_string()).index(CodeExpr::Number(0.0));
        assert_eq!(CodeEmitter::emit_expr(&raw_index), "(a + b)[0]");

        let raw_method = CodeExpr::RawExpr("a + b".to_string()).method_call("Foo", vec![]);
        assert_eq!(CodeEmitter::emit_expr(&raw_method), "(a + b).Foo()");
    }

    #[test]
    fn test_p1_3_unary_pow_and_nested_unary_parentheses() {
        let not_pow = CodeExpr::binary(
            CodeExpr::unary(UnaryOp::Not, CodeExpr::ident("x")),
            BinaryOp::Pow,
            CodeExpr::Number(2.0),
        );
        assert_eq!(CodeEmitter::emit_expr(&not_pow), "(!x) ** 2");

        let plus_pow = CodeExpr::binary(
            CodeExpr::unary(UnaryOp::Plus, CodeExpr::ident("x")),
            BinaryOp::Pow,
            CodeExpr::Number(2.0),
        );
        assert_eq!(CodeEmitter::emit_expr(&plus_pow), "(+x) ** 2");

        let pow_not = CodeExpr::binary(
            CodeExpr::ident("a"),
            BinaryOp::Pow,
            CodeExpr::unary(UnaryOp::Not, CodeExpr::ident("b")),
        );
        assert_eq!(CodeEmitter::emit_expr(&pow_not), "a ** (!b)");

        let plus_plus = CodeExpr::unary(
            UnaryOp::Plus,
            CodeExpr::unary(UnaryOp::Plus, CodeExpr::ident("x")),
        );
        assert_eq!(CodeEmitter::emit_expr(&plus_plus), "+(+x)");

        let not_plus = CodeExpr::unary(
            UnaryOp::Not,
            CodeExpr::unary(UnaryOp::Plus, CodeExpr::ident("x")),
        );
        assert_eq!(CodeEmitter::emit_expr(&not_plus), "!(+x)");

        let not_not = CodeExpr::unary(
            UnaryOp::Not,
            CodeExpr::unary(UnaryOp::Not, CodeExpr::ident("x")),
        );
        assert_eq!(CodeEmitter::emit_expr(&not_not), "!(!x)");
    }

    #[test]
    fn test_blank_line_raw_lvalue_empty_blocks_and_edge_numbers() {
        let module = CodeModule::new(vec![
            CodeStmt::Assign {
                target: CodeLValue::ident("list")
                    .index(CodeExpr::Number(0.0))
                    .member("x"),
                op: AssignOp::Assign,
                value: CodeExpr::Number(1.0),
            },
            CodeStmt::Assign {
                target: CodeLValue::raw("custom[k].v"),
                op: AssignOp::Assign,
                value: CodeExpr::Number(1e16),
            },
            CodeStmt::BlankLine,
            CodeStmt::If {
                cond: CodeExpr::Bool(true),
                then_body: vec![],
                elseifs: vec![],
                else_body: Some(vec![CodeStmt::ExprStmt(CodeExpr::Number(1e-6))]),
            },
            CodeStmt::While {
                cond: CodeExpr::Bool(false),
                body: vec![],
            },
            CodeStmt::For {
                var: "i".to_string(),
                iter: CodeExpr::Range {
                    start: None,
                    stop: Box::new(CodeExpr::Number(3.0)),
                    step: None,
                },
                body: vec![],
            },
            CodeStmt::RawLines(vec![]),
            CodeStmt::RawLines(vec!["a = 1\r\n   \t  \nb = 2".to_string()]),
            CodeStmt::ExprStmt(CodeExpr::Number(f64::INFINITY)),
            CodeStmt::ExprStmt(CodeExpr::Number(f64::NEG_INFINITY)),
        ]);

        let expected = "\
list[0].x = 1
custom[k].v = 10000000000000000

if true
else
\t0.000001
while false
for i in Range(3)
a = 1

b = 2
null
null
";
        assert_eq!(CodeEmitter::emit(&module), expected);
    }
}
