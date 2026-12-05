//! v3 编译器宏展开与续接切分基础接口（`LoweringContext` + `MacroExpander`）
//!
//! 职责边界：M1.7.3 仅建立唯一符号分配、伴生监听器/续接子标签注入及续接切分基础设施，
//! 并内置 1 个探针宏 `wait_seconds` 验证可扩展性；批量业务向游戏模板留待 M3 建设。

use super::ast::{AssignOp, BinaryOp, CallArg, CodeExpr, CodeLValue, CodeStmt, LabelDef};
use crate::error::Result;
use crate::graph::v3::{BlockGraph, MissionFlow, MissionModule, NodeKind, ProjectSymbolTable};
use std::collections::{HashMap, HashSet};

/// 编译期宏展开上下文（负责唯一符号分配与伴生续接子标签缓存）
#[derive(Debug, Default)]
pub struct LoweringContext {
    reserved_symbols: HashSet<String>,
    prefix_counters: HashMap<String, usize>,
    companion_sublabels: Vec<LabelDef>,
}

impl LoweringContext {
    /// 从当前模块收集全部已有标签与变量名作为保留集，构造防碰撞展开上下文
    pub fn from_module(module: &MissionModule) -> Self {
        let mut ctx = Self::default();
        ctx.collect_block_symbols(&module.init);
        for func in &module.functions {
            ctx.reserved_symbols.insert(func.name.clone());
            for p in &func.params {
                ctx.reserved_symbols.insert(p.clone());
            }
            ctx.collect_block_symbols(&func.body);
        }
        for lst in &module.listeners {
            ctx.reserved_symbols.insert(lst.name.clone());
            if let Some(vn) = &lst.var_name {
                ctx.reserved_symbols.insert(vn.clone());
            }
            for p in &lst.params {
                ctx.reserved_symbols.insert(p.clone());
            }
            ctx.collect_block_symbols(&lst.body);
        }
        for flow in &module.flows {
            ctx.collect_flow_symbols(flow);
        }
        ctx
    }

    /// 手动额外保留一个符号名（例如跨文件符号表标签或句柄）
    pub fn reserve_symbol(&mut self, sym: &str) {
        if !sym.trim().is_empty() {
            self.reserved_symbols.insert(sym.trim().to_string());
        }
    }

    /// 将工程级符号表中的全部顶层标签与顶层句柄变量纳入保留集
    pub fn reserve_project_symbols(&mut self, symbols: &ProjectSymbolTable) {
        for label in symbols.top_level_labels.keys() {
            self.reserved_symbols.insert(label.clone());
        }
        for handle in symbols.top_level_handles.keys() {
            self.reserved_symbols.insert(handle.clone());
        }
    }

    fn collect_flow_symbols(&mut self, flow: &MissionFlow) {
        self.reserved_symbols.insert(flow.name.clone());
        self.reserved_symbols.insert(flow.var_name.clone());
        for var in &flow.shared_vars {
            self.reserved_symbols.insert(var.name.clone());
        }
        self.collect_block_symbols(&flow.init_body);
        for lst in &flow.local_listeners {
            self.reserved_symbols.insert(lst.name.clone());
            if let Some(vn) = &lst.var_name {
                self.reserved_symbols.insert(vn.clone());
            }
            self.collect_block_symbols(&lst.body);
        }
        for phase in &flow.phases {
            self.reserved_symbols.insert(phase.name.clone());
            for p in &phase.params {
                self.reserved_symbols.insert(p.clone());
            }
            self.collect_block_symbols(&phase.body);
            for plst in &phase.local_listeners {
                self.reserved_symbols.insert(plst.name.clone());
                if let Some(vn) = &plst.var_name {
                    self.reserved_symbols.insert(vn.clone());
                }
                self.collect_block_symbols(&plst.body);
            }
            for lfn in &phase.local_functions {
                self.reserved_symbols.insert(lfn.name.clone());
                for p in &lfn.params {
                    self.reserved_symbols.insert(p.clone());
                }
                self.collect_block_symbols(&lfn.body);
            }
        }
    }

    fn collect_block_symbols(&mut self, graph: &BlockGraph) {
        for node in &graph.nodes {
            if let Some(res) = &node.result_var {
                self.reserved_symbols.insert(res.clone());
            }
            match &node.kind {
                NodeKind::For { var } => {
                    self.reserved_symbols.insert(var.clone());
                }
                NodeKind::SetVar { target, .. } => {
                    self.reserved_symbols.insert(target.trim().to_string());
                }
                NodeKind::GlobalVar { name, .. } | NodeKind::LocalVar { name, .. } => {
                    self.reserved_symbols.insert(name.clone());
                }
                _ => {}
            }
        }
    }

    /// 分配一个绝不与当前模块及既有临时符号冲突的局部变量名 `__cm2_<prefix>_<n>`
    pub fn fresh_local_var(&mut self, prefix: &str) -> String {
        self.fresh_ident(prefix)
    }

    /// 分配一个绝不与当前模块及既有标签冲突的子标签名 `__cm2_<prefix>_<n>`
    pub fn fresh_label(&mut self, prefix: &str) -> String {
        self.fresh_ident(prefix)
    }

    fn fresh_ident(&mut self, prefix: &str) -> String {
        let entry = self.prefix_counters.entry(prefix.to_string()).or_insert(0);
        loop {
            *entry += 1;
            let candidate = format!("__cm2_{prefix}_{}", *entry);
            if self.reserved_symbols.insert(candidate.clone()) {
                return candidate;
            }
        }
    }

    /// 注册一个与当前流程平级/嵌套在所属状态机内的伴生续接子标签
    pub fn push_sublabel(&mut self, label: LabelDef) {
        self.companion_sublabels.push(label);
    }

    /// 取出并清空当前累计的伴生续接子标签
    pub fn take_sublabels(&mut self) -> Vec<LabelDef> {
        std::mem::take(&mut self.companion_sublabels)
    }
}

/// 单个宏节点降级输入
pub struct MacroExpansionInput<'a> {
    /// 主参数（`wait_seconds` 为 `seconds` 数值表达式）
    pub primary_arg: CodeExpr,
    /// 当前所属状态机的线程表达式（通常为 `"thread"`）
    pub thread_expr: &'a str,
    /// 消费掉后续尾链并降级后的 AST 语句列表
    pub continuation_body: Vec<CodeStmt>,
    /// 需要跨 `Goto` 透传给续接子标签的活跃局部前置变量（已去重、保持确定顺序）
    pub passthrough_vars: Vec<String>,
    /// 当前宏是否位于 `If` 分支体内部（为真时末尾须补 `return` 防同帧穿透 `out_next`）
    pub in_if_branch: bool,
}

/// 单个宏节点降级输出
pub struct MacroExpansionOutput {
    /// 留在宏原位发射的语句（如 `Local` 计时器、监听器绑定及可选防穿透 `return`）
    pub inline_stmts: Vec<CodeStmt>,
    /// 附加在当前块内部的伴生局部监听器标签
    pub companion_listeners: Vec<LabelDef>,
}

/// 宏降级扩展接口
pub trait MacroExpander {
    /// 对应 `NodeKind::Macro { macro_id }`
    fn macro_id(&self) -> &'static str;

    /// 将宏节点展开为原位语句、伴生监听器及续接子标签
    fn expand(
        &self,
        ctx: &mut LoweringContext,
        input: MacroExpansionInput<'_>,
    ) -> Result<MacroExpansionOutput>;
}

/// M1.7.3 探针宏：`wait_seconds(seconds)`
///
/// 展开模式：
/// - 原位：`Local("__cm2_wait_t_k", 0)`、`Local("__cm2_wait_h_k", CreateListenerLocal("__cm2_wait_l_k"))`
///   （若位于 `If` 分支内部则紧跟 `return` 防止同帧穿透到 `If.out_next`）
/// - 伴生监听器 `__cm2_wait_l_k:`：累加 `_timediff`，达标后先显式自毁句柄 `= null` 再 `thread.Goto(next_label, ...)`
/// - 伴生续接子标签 `__cm2_wait_next_k:`：容纳宏之后及外围 `If.out_next` 全部续接语句
pub struct WaitSecondsExpander;

impl MacroExpander for WaitSecondsExpander {
    fn macro_id(&self) -> &'static str {
        "wait_seconds"
    }

    fn expand(
        &self,
        ctx: &mut LoweringContext,
        input: MacroExpansionInput<'_>,
    ) -> Result<MacroExpansionOutput> {
        let timer_var = ctx.fresh_local_var("wait_t");
        let is_simple_duration = matches!(input.primary_arg, CodeExpr::Number(_) | CodeExpr::Ident(_));
        let duration_var = (!is_simple_duration).then(|| ctx.fresh_local_var("wait_d"));
        let handle_var = ctx.fresh_local_var("wait_h");
        let listener_label = ctx.fresh_label("wait_l");
        let next_label = ctx.fresh_label("wait_next");

        let mut goto_args = vec![CallArg::pos(CodeExpr::string(&next_label))];
        for var in &input.passthrough_vars {
            goto_args.push(CallArg::named(var, CodeExpr::ident(var)));
        }

        let compare_rhs = match &duration_var {
            Some(d_var) => CodeExpr::ident(d_var),
            None => input.primary_arg.clone(),
        };

        let listener_def = LabelDef::new(
            &listener_label,
            vec![
                CodeStmt::Assign {
                    target: CodeLValue::ident(&timer_var),
                    op: AssignOp::AddAssign,
                    value: CodeExpr::ident("_timediff"),
                },
                CodeStmt::If {
                    cond: CodeExpr::binary(
                        CodeExpr::ident(&timer_var),
                        BinaryOp::Ge,
                        compare_rhs,
                    ),
                    then_body: vec![
                        CodeStmt::Assign {
                            target: CodeLValue::ident(&handle_var),
                            op: AssignOp::Assign,
                            value: CodeExpr::Null,
                        },
                        CodeStmt::ExprStmt(
                            CodeExpr::ident(input.thread_expr).method_call("Goto", goto_args),
                        ),
                    ],
                    elseifs: vec![],
                    else_body: None,
                },
            ],
        );

        let mut inline_stmts = vec![CodeStmt::ExprStmt(CodeExpr::call(
            "Local",
            vec![
                CallArg::pos(CodeExpr::string(&timer_var)),
                CallArg::pos(CodeExpr::Number(0.0)),
            ],
        ))];
        if let Some(d_var) = duration_var {
            inline_stmts.push(CodeStmt::ExprStmt(CodeExpr::call(
                "Local",
                vec![
                    CallArg::pos(CodeExpr::string(&d_var)),
                    CallArg::pos(input.primary_arg),
                ],
            )));
        }
        inline_stmts.push(CodeStmt::ExprStmt(CodeExpr::call(
            "Local",
            vec![
                CallArg::pos(CodeExpr::string(&handle_var)),
                CallArg::pos(CodeExpr::call(
                    "CreateListenerLocal",
                    vec![CallArg::pos(CodeExpr::string(&listener_label))],
                )),
            ],
        )));
        if input.in_if_branch {
            inline_stmts.push(CodeStmt::Return(None));
        }

        ctx.push_sublabel(LabelDef::new(&next_label, input.continuation_body));

        Ok(MacroExpansionOutput {
            inline_stmts,
            companion_listeners: vec![listener_def],
        })
    }
}

/// 按 `macro_id` 查找内置宏展开器
pub fn lookup_macro_expander(macro_id: &str) -> Option<&'static dyn MacroExpander> {
    static WAIT_SECONDS: WaitSecondsExpander = WaitSecondsExpander;
    match macro_id {
        "wait_seconds" => Some(&WAIT_SECONDS),
        _ => None,
    }
}

/// 扫描一段 `CodeStmt` AST 中直接引用的标识符名（用于续接变量按需透传）
pub fn collect_ident_refs_in_stmts(stmts: &[CodeStmt], out: &mut HashSet<String>) {
    for stmt in stmts {
        match stmt {
            CodeStmt::Label(label) => collect_ident_refs_in_stmts(&label.body, out),
            CodeStmt::Assign { target, value, .. } => {
                collect_ident_refs_in_lvalue(target, out);
                collect_ident_refs_in_expr(value, out);
            }
            CodeStmt::ExprStmt(expr) => collect_ident_refs_in_expr(expr, out),
            CodeStmt::If {
                cond,
                then_body,
                elseifs,
                else_body,
            } => {
                collect_ident_refs_in_expr(cond, out);
                collect_ident_refs_in_stmts(then_body, out);
                for (ei_cond, ei_body) in elseifs {
                    collect_ident_refs_in_expr(ei_cond, out);
                    collect_ident_refs_in_stmts(ei_body, out);
                }
                if let Some(eb) = else_body {
                    collect_ident_refs_in_stmts(eb, out);
                }
            }
            CodeStmt::While { cond, body } => {
                collect_ident_refs_in_expr(cond, out);
                collect_ident_refs_in_stmts(body, out);
            }
            CodeStmt::For { iter, body, .. } => {
                collect_ident_refs_in_expr(iter, out);
                collect_ident_refs_in_stmts(body, out);
            }
            CodeStmt::Return(Some(expr)) => collect_ident_refs_in_expr(expr, out),
            CodeStmt::Return(None)
            | CodeStmt::Break
            | CodeStmt::Comment(_)
            | CodeStmt::BlankLine => {}
            CodeStmt::RawLines(lines) => {
                for line in lines {
                    for tok in line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
                        if !tok.is_empty() {
                            out.insert(tok.to_string());
                        }
                    }
                }
            }
        }
    }
}

fn collect_ident_refs_in_lvalue(lvalue: &CodeLValue, out: &mut HashSet<String>) {
    match lvalue {
        CodeLValue::Ident(name) => {
            out.insert(name.clone());
        }
        CodeLValue::Member { base, .. } => collect_ident_refs_in_lvalue(base, out),
        CodeLValue::Index { base, key } => {
            collect_ident_refs_in_lvalue(base, out);
            collect_ident_refs_in_expr(key, out);
        }
        CodeLValue::Raw(raw) => {
            for tok in raw.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
                if !tok.is_empty() {
                    out.insert(tok.to_string());
                }
            }
        }
    }
}

fn collect_ident_refs_in_expr(expr: &CodeExpr, out: &mut HashSet<String>) {
    match expr {
        CodeExpr::Null | CodeExpr::Bool(_) | CodeExpr::Number(_) | CodeExpr::String(_) => {}
        CodeExpr::Ident(name) => {
            out.insert(name.clone());
        }
        CodeExpr::Member { base, .. } => collect_ident_refs_in_expr(base, out),
        CodeExpr::Index { base, key } => {
            collect_ident_refs_in_expr(base, out);
            collect_ident_refs_in_expr(key, out);
        }
        CodeExpr::Unary { expr, .. } => collect_ident_refs_in_expr(expr, out),
        CodeExpr::Binary { left, right, .. } => {
            collect_ident_refs_in_expr(left, out);
            collect_ident_refs_in_expr(right, out);
        }
        CodeExpr::Call { args, .. } | CodeExpr::CreateList(args) => {
            for arg in args {
                match arg {
                    CallArg::Positional(e) | CallArg::Named(_, e) => {
                        collect_ident_refs_in_expr(e, out);
                    }
                }
            }
        }
        CodeExpr::MethodCall { target, args, .. } => {
            collect_ident_refs_in_expr(target, out);
            for arg in args {
                match arg {
                    CallArg::Positional(e) | CallArg::Named(_, e) => {
                        collect_ident_refs_in_expr(e, out);
                    }
                }
            }
        }
        CodeExpr::Vector { x, y, z } => {
            collect_ident_refs_in_expr(x, out);
            collect_ident_refs_in_expr(y, out);
            if let Some(zv) = z {
                collect_ident_refs_in_expr(zv, out);
            }
        }
        CodeExpr::Quaternion { rx, ry, rz, rw } => {
            collect_ident_refs_in_expr(rx, out);
            collect_ident_refs_in_expr(ry, out);
            collect_ident_refs_in_expr(rz, out);
            collect_ident_refs_in_expr(rw, out);
        }
        CodeExpr::Color { r, g, b, a } => {
            collect_ident_refs_in_expr(r, out);
            collect_ident_refs_in_expr(g, out);
            collect_ident_refs_in_expr(b, out);
            if let Some(av) = a {
                collect_ident_refs_in_expr(av, out);
            }
        }
        CodeExpr::Range { start, stop, step } => {
            if let Some(s) = start {
                collect_ident_refs_in_expr(s, out);
            }
            collect_ident_refs_in_expr(stop, out);
            if let Some(st) = step {
                collect_ident_refs_in_expr(st, out);
            }
        }
        CodeExpr::RawExpr(raw) => {
            for tok in raw.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
                if !tok.is_empty() {
                    out.insert(tok.to_string());
                }
            }
        }
    }
}
