//! v3 图内核验证器（`GraphValidator`）、`.code` 标识符校验与多文件工程符号表

use super::edge::{Edge, EdgeKind};
use super::expr_lexer::validate_inline_expr_syntax;
use super::module::{BlockGraph, ListenerBlock, MissionFlow, MissionModule};
use super::node::{Node, NodeKind, StateQueryKind};
use super::value::{ParamBinaryOp, ParamExpr, ParamUnaryOp, ParamValue, PortType};
use crate::api::catalog::{ApiCatalog, ApiDefaultValue, ApiEntry, ApiEntryKind, ApiParamSpec, ApiParamType, ArgStyle};
use crate::error::FlowError;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

const CODE_RESERVED_WORDS: &[&str] = &[
    "if", "elseif", "else", "while", "for", "in", "break", "return", "true", "false", "null",
];

const READONLY_GLOBALS: &[&str] = &["_state", "_stagechanged", "_timediff", "_time", "_name"];

/// 校验字符串是否为合法的 `.code` 标识符
///
/// 规则：匹配 `^[A-Za-z_][A-Za-z0-9_]*$` 且不能为 `.code` 关键字或内置常量
/// （`if`/`elseif`/`else`/`while`/`for`/`in`/`break`/`return`/`true`/`false`/`null`）。
pub fn is_valid_code_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return false;
    }
    !CODE_RESERVED_WORDS.contains(&s)
}

/// 验证问题严重级别
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValidationSeverity {
    /// 阻塞错误，禁止继续代码生成或导出
    Error,
    /// 非阻塞警告
    Warning,
}

/// 单条结构化验证诊断信息
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    /// 严重级别
    pub severity: ValidationSeverity,
    /// 机器可读错误码
    pub code: String,
    /// 人类可读诊断描述
    pub message: String,
    /// 所属模块 ID
    pub module_id: Option<String>,
    /// 所属块 ID
    pub block_id: Option<String>,
    /// 关联节点 ID
    pub node_id: Option<String>,
    /// 关联边 ID
    pub edge_id: Option<String>,
}

/// 图/工程验证报告
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationReport {
    /// 收集到的全部问题列表
    pub issues: Vec<ValidationIssue>,
}

impl ValidationReport {
    /// 是否不存在阻塞错误（允许存在 `Warning`）
    pub fn is_ok(&self) -> bool {
        !self
            .issues
            .iter()
            .any(|i| i.severity == ValidationSeverity::Error)
    }

    /// 返回全部阻塞错误列表
    pub fn errors(&self) -> Vec<&ValidationIssue> {
        self.issues
            .iter()
            .filter(|i| i.severity == ValidationSeverity::Error)
            .collect()
    }

    /// 返回全部非阻塞警告列表
    pub fn warnings(&self) -> Vec<&ValidationIssue> {
        self.issues
            .iter()
            .filter(|i| i.severity == ValidationSeverity::Warning)
            .collect()
    }

    /// 将诊断报告转换为通用 `FlowError` 列表
    pub fn into_flow_errors(&self) -> Vec<FlowError> {
        self.issues
            .iter()
            .map(|issue| match issue.severity {
                ValidationSeverity::Warning => FlowError::Warning(issue.message.clone()),
                ValidationSeverity::Error => {
                    if issue.code == "CYCLE_DETECTED" {
                        let affected = issue
                            .node_id
                            .as_ref()
                            .map_or_else(Vec::new, |id| vec![id.clone()]);
                        FlowError::CycleDetected(affected)
                    } else if issue.code == "MISSING_ENDPOINT" {
                        FlowError::ConnectionError(issue.message.clone())
                    } else {
                        FlowError::Validation(issue.message.clone())
                    }
                }
            })
            .collect()
    }
}

/// 多 `.code` 文件共享的顶层符号表（同一工程内共享全局标签与顶层句柄命名空间）
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSymbolTable {
    /// 顶层标签名 -> 定义所在模块 ID
    pub top_level_labels: HashMap<String, String>,
    /// 顶层自动启动线程/监听器句柄变量名 -> 定义所在模块 ID
    #[serde(default)]
    pub top_level_handles: HashMap<String, String>,
}

impl ProjectSymbolTable {
    /// 由工程内全部模块汇总构建顶层符号表，并检测跨模块/模块内顶层标签与句柄重名冲突
    pub fn from_modules(modules: &[&MissionModule]) -> (Self, Vec<ValidationIssue>) {
        let mut table = Self::default();
        let mut issues = Vec::new();

        for module in modules {
            for flow in &module.flows {
                table.insert_top_level(&flow.name, &module.id, &flow.id, &mut issues);
                if flow.auto_start {
                    let vn = flow.var_name.trim();
                    if !vn.is_empty() {
                        table.insert_top_level_handle(vn, &module.id, &flow.id, &mut issues);
                    }
                }
            }
            for func in &module.functions {
                table.insert_top_level(&func.name, &module.id, &func.id, &mut issues);
            }
            for listener in &module.listeners {
                table.insert_top_level(&listener.name, &module.id, &listener.id, &mut issues);
                if listener.auto_spawn
                    && let Some(vn) = listener
                        .var_name
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                {
                    table.insert_top_level_handle(vn, &module.id, &listener.id, &mut issues);
                }
            }
        }

        (table, issues)
    }

    fn insert_top_level(
        &mut self,
        label: &str,
        module_id: &str,
        block_id: &str,
        issues: &mut Vec<ValidationIssue>,
    ) {
        if let Some(prev_module) = self.top_level_labels.get(label) {
            issues.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                code: "DUPLICATE_TOP_LEVEL_LABEL".to_string(),
                message: format!(
                    "duplicate top-level label `{label}` (first defined in module `{prev_module}`, repeated in `{module_id}`)"
                ),
                module_id: Some(module_id.to_string()),
                block_id: Some(block_id.to_string()),
                node_id: None,
                edge_id: None,
            });
        } else {
            self.top_level_labels
                .insert(label.to_string(), module_id.to_string());
        }
    }

    fn insert_top_level_handle(
        &mut self,
        var_name: &str,
        module_id: &str,
        block_id: &str,
        issues: &mut Vec<ValidationIssue>,
    ) {
        if let Some(prev_module) = self.top_level_handles.get(var_name) {
            issues.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                code: "DUPLICATE_HANDLE_VAR".to_string(),
                message: format!(
                    "duplicate top-level handle variable `{var_name}` (first defined in module `{prev_module}`, repeated in `{module_id}`)"
                ),
                module_id: Some(module_id.to_string()),
                block_id: Some(block_id.to_string()),
                node_id: None,
                edge_id: None,
            });
        } else {
            self.top_level_handles
                .insert(var_name.to_string(), module_id.to_string());
        }
    }

    /// 检查给定名称是否为工程中已定义的顶层标签
    pub fn contains_top_level(&self, label: &str) -> bool {
        self.top_level_labels.contains_key(label)
    }

    /// 查询顶层标签所属的模块 ID
    pub fn module_of(&self, label: &str) -> Option<&str> {
        self.top_level_labels.get(label).map(String::as_str)
    }

    /// 检查给定变量名是否为工程中已占用的顶层自动启动句柄
    pub fn contains_top_level_handle(&self, var_name: &str) -> bool {
        self.top_level_handles.contains_key(var_name)
    }

    /// 查询顶层自动启动句柄所属的模块 ID
    pub fn handle_module_of(&self, var_name: &str) -> Option<&str> {
        self.top_level_handles.get(var_name).map(String::as_str)
    }
}

/// v3 图与工程验证器
pub struct GraphValidator;

impl GraphValidator {
    /// 验证单个模块（基于模块自身构建的符号表）
    pub fn validate_module(module: &MissionModule, catalog: &ApiCatalog) -> ValidationReport {
        let (symbols, mut issues) = ProjectSymbolTable::from_modules(&[module]);
        let mut ctx = ValidationCtx {
            module_id: &module.id,
            catalog,
            symbols: &symbols,
            issues: Vec::new(),
        };
        validate_module_contents(module, &mut ctx, false);
        issues.extend(ctx.issues);
        ValidationReport { issues }
    }

    /// 在给定多文件符号表上下文下验证单个模块
    pub fn validate_module_with_symbols(
        module: &MissionModule,
        catalog: &ApiCatalog,
        symbols: &ProjectSymbolTable,
    ) -> ValidationReport {
        let mut ctx = ValidationCtx {
            module_id: &module.id,
            catalog,
            symbols,
            issues: Vec::new(),
        };
        validate_module_contents(module, &mut ctx, true);
        ValidationReport { issues: ctx.issues }
    }

    /// 跨多 `.code` 模块验证完整工程
    pub fn validate_project(
        modules: &[&MissionModule],
        catalog: &ApiCatalog,
    ) -> ValidationReport {
        let (symbols, mut issues) = ProjectSymbolTable::from_modules(modules);
        for module in modules {
            let mut ctx = ValidationCtx {
                module_id: &module.id,
                catalog,
                symbols: &symbols,
                issues: Vec::new(),
            };
            validate_module_contents(module, &mut ctx, false);
            issues.extend(ctx.issues);
        }
        ValidationReport { issues }
    }
}

struct ValidationCtx<'a> {
    module_id: &'a str,
    catalog: &'a ApiCatalog,
    symbols: &'a ProjectSymbolTable,
    issues: Vec<ValidationIssue>,
}

impl<'a> ValidationCtx<'a> {
    fn error(
        &mut self,
        code: &str,
        message: String,
        block_id: Option<&str>,
        node_id: Option<&str>,
        edge_id: Option<&str>,
    ) {
        self.issues.push(ValidationIssue {
            severity: ValidationSeverity::Error,
            code: code.to_string(),
            message,
            module_id: Some(self.module_id.to_string()),
            block_id: block_id.map(ToString::to_string),
            node_id: node_id.map(ToString::to_string),
            edge_id: edge_id.map(ToString::to_string),
        });
    }

    fn warning(
        &mut self,
        code: &str,
        message: String,
        block_id: Option<&str>,
        node_id: Option<&str>,
        edge_id: Option<&str>,
    ) {
        self.issues.push(ValidationIssue {
            severity: ValidationSeverity::Warning,
            code: code.to_string(),
            message,
            module_id: Some(self.module_id.to_string()),
            block_id: block_id.map(ToString::to_string),
            node_id: node_id.map(ToString::to_string),
            edge_id: edge_id.map(ToString::to_string),
        });
    }

    fn check_ident(&mut self, ident: &str, role: &str, block_id: Option<&str>, node_id: Option<&str>) {
        if !is_valid_code_ident(ident) {
            self.error(
                "INVALID_IDENTIFIER",
                format!("{role} `{ident}` is not a valid .code identifier"),
                block_id,
                node_id,
                None,
            );
        }
    }

    fn check_writable_var_ident(
        &mut self,
        ident: &str,
        role: &str,
        block_id: Option<&str>,
        node_id: Option<&str>,
    ) {
        self.check_ident(ident, role, block_id, node_id);
        if READONLY_GLOBALS.contains(&ident) {
            self.error(
                "READONLY_GLOBAL_WRITE",
                format!("{role} `{ident}` cannot assign or overwrite read-only built-in global"),
                block_id,
                node_id,
                None,
            );
        }
    }
}

fn check_top_level_label<'a>(
    label: &'a str,
    block_id: &str,
    module_id: &str,
    seen: &mut HashSet<&'a str>,
    ctx: &mut ValidationCtx<'_>,
) {
    if !seen.insert(label) {
        ctx.error(
            "DUPLICATE_TOP_LEVEL_LABEL",
            format!("duplicate top-level label `{label}` in module `{module_id}`"),
            Some(block_id),
            None,
            None,
        );
    } else if let Some(owner) = ctx.symbols.module_of(label)
        && owner != module_id
    {
        ctx.error(
            "DUPLICATE_TOP_LEVEL_LABEL",
            format!(
                "top-level label `{label}` in module `{module_id}` conflicts with module `{owner}`"
            ),
            Some(block_id),
            None,
            None,
        );
    }
}

fn check_top_level_handle<'a>(
    var_name: &'a str,
    block_id: &str,
    module_id: &str,
    seen: &mut HashSet<&'a str>,
    ctx: &mut ValidationCtx<'_>,
) {
    if !seen.insert(var_name) {
        ctx.error(
            "DUPLICATE_HANDLE_VAR",
            format!("duplicate top-level handle variable `{var_name}` in module `{module_id}`"),
            Some(block_id),
            None,
            None,
        );
    } else if let Some(owner) = ctx.symbols.handle_module_of(var_name)
        && owner != module_id
    {
        ctx.error(
            "DUPLICATE_HANDLE_VAR",
            format!(
                "top-level handle variable `{var_name}` in module `{module_id}` conflicts with module `{owner}`"
            ),
            Some(block_id),
            None,
            None,
        );
    }
}

type ScopeVars = HashMap<String, PortType>;

fn base_builtin_scope_vars(include_callback_data: bool) -> ScopeVars {
    let mut vars = ScopeVars::from([
        ("_state".to_string(), PortType::List),
        ("_stagechanged".to_string(), PortType::Boolean),
        ("_timediff".to_string(), PortType::Number),
        ("_time".to_string(), PortType::Number),
        ("_save".to_string(), PortType::List),
        ("_settings".to_string(), PortType::List),
        ("_mod".to_string(), PortType::List),
        ("_mods".to_string(), PortType::List),
        ("_name".to_string(), PortType::String),
        ("_this".to_string(), PortType::Object),
        ("_args".to_string(), PortType::List),
        ("_result".to_string(), PortType::Any),
        ("_eventdata".to_string(), PortType::Any),
        ("_eventname".to_string(), PortType::String),
    ]);
    if include_callback_data {
        vars.insert("data".to_string(), PortType::Any);
    }
    vars
}

fn infer_standalone_param_type(val: &ParamValue, scope_vars: &ScopeVars) -> PortType {
    match val {
        ParamValue::Null | ParamValue::Expr(_) => PortType::Any,
        ParamValue::Ref { .. } => PortType::Any,
        ParamValue::Var(name) => scope_vars.get(name.trim()).copied().unwrap_or(PortType::Any),
        ParamValue::Literal(lit) => match lit {
            ApiDefaultValue::Null => PortType::Any,
            ApiDefaultValue::Bool(_) => PortType::Boolean,
            ApiDefaultValue::Number(_) => PortType::Number,
            ApiDefaultValue::String(_) => PortType::String,
            ApiDefaultValue::Vec3(_) => PortType::Vector,
            ApiDefaultValue::Quat(_) => PortType::Quaternion,
            ApiDefaultValue::Color(_) => PortType::Color,
        },
        ParamValue::List(_) | ParamValue::Map(_) => PortType::List,
        ParamValue::Op(expr) => match expr.as_ref() {
            ParamExpr::Unary { op, operand } => match op {
                ParamUnaryOp::Not => PortType::Boolean,
                ParamUnaryOp::Plus | ParamUnaryOp::Neg => {
                    match infer_standalone_param_type(operand, scope_vars) {
                        PortType::Number => PortType::Number,
                        _ => PortType::Any,
                    }
                }
            },
            ParamExpr::Binary { op, left, right } => match op {
                ParamBinaryOp::In
                | ParamBinaryOp::Lt
                | ParamBinaryOp::Le
                | ParamBinaryOp::Gt
                | ParamBinaryOp::Ge
                | ParamBinaryOp::Eq
                | ParamBinaryOp::Ne
                | ParamBinaryOp::And
                | ParamBinaryOp::Xor
                | ParamBinaryOp::Or
                | ParamBinaryOp::ShortAnd
                | ParamBinaryOp::ShortOr => PortType::Boolean,
                ParamBinaryOp::Pow
                | ParamBinaryOp::Mul
                | ParamBinaryOp::Div
                | ParamBinaryOp::FloorDiv
                | ParamBinaryOp::Mod
                | ParamBinaryOp::Sub => PortType::Number,
                ParamBinaryOp::Add => {
                    let l = infer_standalone_param_type(left, scope_vars);
                    let r = infer_standalone_param_type(right, scope_vars);
                    if l == PortType::String || r == PortType::String {
                        PortType::String
                    } else if l == PortType::Number && r == PortType::Number {
                        PortType::Number
                    } else {
                        PortType::Any
                    }
                }
            },
            ParamExpr::Member { .. } | ParamExpr::Index { .. } => PortType::Any,
        },
    }
}

fn collect_declared_vars_from_graph(
    graph: &BlockGraph,
    catalog: &ApiCatalog,
    out: &mut ScopeVars,
) {
    for node in &graph.nodes {
        match &node.kind {
            NodeKind::For { var } => {
                out.entry(var.clone()).or_insert(PortType::Any);
            }
            NodeKind::GlobalVar { name, is_write } | NodeKind::LocalVar { name, is_write }
                if *is_write =>
            {
                out.entry(name.clone()).or_insert(PortType::Any);
            }
            NodeKind::SetVar { target, .. } => {
                let ident = target.trim();
                if is_valid_code_ident(ident) {
                    let inferred = node
                        .params
                        .get("value")
                        .map_or(PortType::Any, |v| infer_standalone_param_type(v, out));
                    out.entry(ident.to_string()).or_insert(inferred);
                }
            }
            _ => {}
        }
        if let Some(res_var) = node
            .result_var
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let inferred = node
                .output_ports(catalog)
                .into_iter()
                .find(|p| p.port_type != PortType::Flow)
                .map_or(PortType::Any, |p| p.port_type);
            out.entry(res_var.to_string()).or_insert(inferred);
        }
    }
}

fn validate_module_contents(
    module: &MissionModule,
    ctx: &mut ValidationCtx<'_>,
    check_local_top_level_dups: bool,
) {
    if check_local_top_level_dups {
        let mut seen = HashSet::new();
        let mut seen_top_handles = HashSet::new();
        for flow in &module.flows {
            check_top_level_label(&flow.name, &flow.id, &module.id, &mut seen, ctx);
            if flow.auto_start {
                let vn = flow.var_name.trim();
                if !vn.is_empty() {
                    check_top_level_handle(
                        vn,
                        &flow.id,
                        &module.id,
                        &mut seen_top_handles,
                        ctx,
                    );
                }
            }
        }
        for func in &module.functions {
            check_top_level_label(&func.name, &func.id, &module.id, &mut seen, ctx);
        }
        for listener in &module.listeners {
            check_top_level_label(&listener.name, &listener.id, &module.id, &mut seen, ctx);
            if listener.auto_spawn
                && let Some(vn) = listener
                    .var_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            {
                check_top_level_handle(
                    vn,
                    &listener.id,
                    &module.id,
                    &mut seen_top_handles,
                    ctx,
                );
            }
        }
    }

    let empty_scope = HashSet::new();
    let mut module_scope_vars = base_builtin_scope_vars(false);
    for flow in &module.flows {
        if flow.auto_start && !flow.var_name.trim().is_empty() {
            module_scope_vars.insert(flow.var_name.trim().to_string(), PortType::Object);
        }
    }
    for listener in &module.listeners {
        if listener.auto_spawn
            && let Some(vn) = listener
                .var_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        {
            module_scope_vars.insert(vn.to_string(), PortType::Object);
        }
    }
    collect_declared_vars_from_graph(&module.init, ctx.catalog, &mut module_scope_vars);

    validate_block_graph(
        &module.init,
        &format!("{}:init", module.id),
        &empty_scope,
        &module_scope_vars,
        false,
        ctx,
    );

    for flow in &module.flows {
        validate_mission_flow(flow, &module_scope_vars, ctx);
    }

    for func in &module.functions {
        ctx.check_ident(&func.name, "function label", Some(&func.id), None);
        validate_param_name_list(&func.params, &func.id, ctx);
        let mut fn_scope_vars = module_scope_vars.clone();
        fn_scope_vars.insert("data".to_string(), PortType::Any);
        for p in &func.params {
            fn_scope_vars.entry(p.clone()).or_insert(PortType::Any);
        }
        collect_declared_vars_from_graph(&func.body, ctx.catalog, &mut fn_scope_vars);
        validate_block_graph(
            &func.body,
            &func.id,
            &empty_scope,
            &fn_scope_vars,
            false,
            ctx,
        );
    }

    for listener in &module.listeners {
        validate_listener_block(listener, &empty_scope, &module_scope_vars, false, ctx);
    }
}

fn validate_standalone_param_value(
    value: &ParamValue,
    var_name: &str,
    block_id: &str,
    scope_vars: &ScopeVars,
    ctx: &mut ValidationCtx<'_>,
) {
    match value {
        ParamValue::Ref { node, port } => {
            ctx.error(
                "INVALID_SHARED_VAR_REF",
                format!(
                    "shared variable `{var_name}` cannot reference block port `{node}.{port}`"
                ),
                Some(block_id),
                None,
                None,
            );
        }
        ParamValue::Var(name) => {
            ctx.check_ident(name, "variable reference", Some(block_id), None);
            if is_valid_code_ident(name) && !scope_vars.contains_key(name) {
                ctx.warning(
                    "UNDECLARED_VAR",
                    format!(
                        "shared variable `{var_name}` references `{name}` without static declaration in current scope"
                    ),
                    Some(block_id),
                    None,
                    None,
                );
            }
        }
        ParamValue::Op(expr) => match expr.as_ref() {
            ParamExpr::Unary { operand, .. } => {
                validate_standalone_param_value(operand, var_name, block_id, scope_vars, ctx);
            }
            ParamExpr::Binary { left, right, .. } => {
                validate_standalone_param_value(left, var_name, block_id, scope_vars, ctx);
                validate_standalone_param_value(right, var_name, block_id, scope_vars, ctx);
            }
            ParamExpr::Member { target, field } => {
                ctx.check_ident(field, "member field", Some(block_id), None);
                validate_standalone_param_value(target, var_name, block_id, scope_vars, ctx);
            }
            ParamExpr::Index { target, key } => {
                validate_standalone_param_value(target, var_name, block_id, scope_vars, ctx);
                validate_standalone_param_value(key, var_name, block_id, scope_vars, ctx);
            }
        },
        ParamValue::Expr(raw) => {
            if let Err((code, msg)) = validate_inline_expr_syntax(raw) {
                ctx.error(
                    code,
                    format!("shared variable `{var_name}` inline expression error: {msg}"),
                    Some(block_id),
                    None,
                    None,
                );
            }
        }
        ParamValue::List(items) => {
            for item in items {
                validate_standalone_param_value(item, var_name, block_id, scope_vars, ctx);
            }
        }
        ParamValue::Map(entries) => {
            let mut seen_keys = HashSet::new();
            for (k, v) in entries {
                if !is_valid_code_ident(k) {
                    ctx.error(
                        "INVALID_IDENTIFIER",
                        format!(
                            "map key `{k}` in shared variable `{var_name}` is not a valid .code identifier"
                        ),
                        Some(block_id),
                        None,
                        None,
                    );
                } else if !seen_keys.insert(k.as_str()) {
                    ctx.error(
                        "DUPLICATE_MAP_KEY",
                        format!("duplicate map key `{k}` in shared variable `{var_name}`"),
                        Some(block_id),
                        None,
                        None,
                    );
                }
                validate_standalone_param_value(v, var_name, block_id, scope_vars, ctx);
            }
        }
        ParamValue::Null | ParamValue::Literal(_) => {}
    }
}

fn validate_mission_flow(
    flow: &MissionFlow,
    module_scope_vars: &ScopeVars,
    ctx: &mut ValidationCtx<'_>,
) {
    ctx.check_ident(&flow.name, "flow label", Some(&flow.id), None);
    ctx.check_writable_var_ident(&flow.var_name, "flow variable", Some(&flow.id), None);

    let mut flow_scope_vars = module_scope_vars.clone();
    flow_scope_vars.insert("thread".to_string(), PortType::Object);

    let mut seen_flow_vars: HashSet<&str> = HashSet::from(["thread"]);
    for var in &flow.shared_vars {
        if var.name == "thread" {
            ctx.error(
                "RESERVED_SHARED_VAR",
                format!(
                    "shared variable `{}` in flow `{}` uses reserved handle name `thread`",
                    var.name, flow.name
                ),
                Some(&flow.id),
                None,
                None,
            );
        } else {
            ctx.check_writable_var_ident(&var.name, "shared variable", Some(&flow.id), None);
            if !seen_flow_vars.insert(var.name.as_str()) {
                ctx.error(
                    "DUPLICATE_SHARED_VAR",
                    format!(
                        "duplicate shared variable `{}` in flow `{}`",
                        var.name, flow.name
                    ),
                    Some(&flow.id),
                    None,
                    None,
                );
            }
        }
        validate_standalone_param_value(&var.init, &var.name, &flow.id, &flow_scope_vars, ctx);
        let inferred = infer_standalone_param_type(&var.init, &flow_scope_vars);
        flow_scope_vars.insert(var.name.clone(), inferred);
    }

    for listener in &flow.local_listeners {
        if listener.auto_spawn
            && let Some(vn) = listener
                .var_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        {
            if !seen_flow_vars.insert(vn) {
                ctx.error(
                    "DUPLICATE_HANDLE_VAR",
                    format!(
                        "local listener handle variable `{vn}` in flow `{}` collides with `thread`, a shared variable, or another handle",
                        flow.name
                    ),
                    Some(&listener.id),
                    None,
                    None,
                );
            } else {
                flow_scope_vars.insert(vn.to_string(), PortType::Object);
            }
        }
    }

    validate_standalone_param_values_in_flow(flow, &mut seen_flow_vars, ctx);
    collect_declared_vars_from_graph(&flow.init_body, ctx.catalog, &mut flow_scope_vars);

    // 词法作用域标签唯一性：同一 MissionFlow 内 phase 与 local_listener 不可重名，
    // 但不同 MissionFlow 允许各自拥有同名子标签（如多个流程各自拥有 waitforbutton）。
    let mut flow_scope_labels = HashSet::new();
    for listener in &flow.local_listeners {
        if !flow_scope_labels.insert(listener.name.clone()) {
            ctx.error(
                "DUPLICATE_FLOW_LABEL",
                format!(
                    "duplicate nested label `{}` inside flow `{}`",
                    listener.name, flow.name
                ),
                Some(&listener.id),
                None,
                None,
            );
        }
    }
    for phase in &flow.phases {
        if !flow_scope_labels.insert(phase.name.clone()) {
            ctx.error(
                "DUPLICATE_FLOW_LABEL",
                format!(
                    "duplicate phase label `{}` inside flow `{}`",
                    phase.name, flow.name
                ),
                Some(&phase.id),
                None,
                None,
            );
        }
    }

    validate_block_graph(
        &flow.init_body,
        &format!("{}:init_body", flow.id),
        &flow_scope_labels,
        &flow_scope_vars,
        flow.phases.is_empty(),
        ctx,
    );

    for listener in &flow.local_listeners {
        validate_listener_block(listener, &flow_scope_labels, &flow_scope_vars, false, ctx);
    }

    for phase in &flow.phases {
        ctx.check_ident(&phase.name, "phase label", Some(&phase.id), None);
        validate_param_name_list(&phase.params, &phase.id, ctx);

        let mut phase_scope = flow_scope_labels.clone();
        let mut phase_scope_vars = flow_scope_vars.clone();
        for p in &phase.params {
            phase_scope_vars.entry(p.clone()).or_insert(PortType::Any);
        }

        let mut phase_listener_names = HashSet::new();
        let mut seen_phase_handles: HashSet<&str> = HashSet::from(["thread"]);
        for local_listener in &phase.local_listeners {
            if !phase_listener_names.insert(local_listener.name.as_str()) {
                ctx.error(
                    "DUPLICATE_PHASE_LISTENER_LABEL",
                    format!(
                        "duplicate local listener `{}` inside phase `{}`",
                        local_listener.name, phase.name
                    ),
                    Some(&local_listener.id),
                    None,
                    None,
                );
            }
            if local_listener.auto_spawn
                && let Some(vn) = local_listener
                    .var_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            {
                if !seen_phase_handles.insert(vn) {
                    ctx.error(
                        "DUPLICATE_HANDLE_VAR",
                        format!(
                            "local listener handle variable `{vn}` collides inside phase `{}`",
                            phase.name
                        ),
                        Some(&local_listener.id),
                        None,
                        None,
                    );
                } else {
                    phase_scope_vars.insert(vn.to_string(), PortType::Object);
                }
            }
            phase_scope.insert(local_listener.name.clone());
        }

        let mut phase_local_fn_names = HashSet::new();
        for local_fn in &phase.local_functions {
            ctx.check_ident(
                &local_fn.name,
                "phase local function label",
                Some(&local_fn.id),
                None,
            );
            validate_param_name_list(&local_fn.params, &local_fn.id, ctx);
            if flow_scope_labels.contains(&local_fn.name)
                || phase_listener_names.contains(local_fn.name.as_str())
                || !phase_local_fn_names.insert(local_fn.name.as_str())
            {
                ctx.error(
                    "DUPLICATE_PHASE_LOCAL_LABEL",
                    format!(
                        "phase local function `{}` inside phase `{}` conflicts with flow or phase label",
                        local_fn.name, phase.name
                    ),
                    Some(&local_fn.id),
                    None,
                    None,
                );
            }
            phase_scope.insert(local_fn.name.clone());
        }

        collect_declared_vars_from_graph(&phase.body, ctx.catalog, &mut phase_scope_vars);

        let phase_allows_async =
            phase.local_listeners.is_empty() && phase.local_functions.is_empty();
        validate_block_graph(
            &phase.body,
            &phase.id,
            &phase_scope,
            &phase_scope_vars,
            phase_allows_async,
            ctx,
        );
        check_reserved_bind_local_thread(&phase.body, &phase.id, ctx);
        for local_listener in &phase.local_listeners {
            validate_listener_block(
                local_listener,
                &phase_scope,
                &phase_scope_vars,
                false,
                ctx,
            );
            check_reserved_bind_local_thread(&local_listener.body, &local_listener.id, ctx);
        }
        for local_fn in &phase.local_functions {
            let mut fn_scope_vars = phase_scope_vars.clone();
            fn_scope_vars.insert("data".to_string(), PortType::Any);
            for p in &local_fn.params {
                fn_scope_vars.entry(p.clone()).or_insert(PortType::Any);
            }
            collect_declared_vars_from_graph(&local_fn.body, ctx.catalog, &mut fn_scope_vars);
            validate_block_graph(
                &local_fn.body,
                &local_fn.id,
                &phase_scope,
                &fn_scope_vars,
                false,
                ctx,
            );
            check_reserved_bind_local_thread(&local_fn.body, &local_fn.id, ctx);
        }
    }
}

fn validate_standalone_param_values_in_flow<'a>(
    flow: &'a MissionFlow,
    seen_flow_vars: &mut HashSet<&'a str>,
    ctx: &mut ValidationCtx<'_>,
) {
    for node in &flow.init_body.nodes {
        if !node.bind_local {
            continue;
        }
        if let Some(res_var) = node.result_var.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            if res_var == "thread" {
                ctx.error(
                    "RESERVED_SHARED_VAR",
                    format!(
                        "bind_local variable `{res_var}` on node `{}` in flow `{}` uses reserved handle name `thread`",
                        node.id, flow.name
                    ),
                    Some(&flow.id),
                    Some(&node.id),
                    None,
                );
            } else if !seen_flow_vars.insert(res_var) {
                ctx.error(
                    "DUPLICATE_SHARED_VAR",
                    format!(
                        "bind_local variable `{res_var}` in flow `{}` collides with shared_vars or another handle",
                        flow.name
                    ),
                    Some(&flow.id),
                    Some(&node.id),
                    None,
                );
            }
        }
    }
    for listener in &flow.local_listeners {
        check_reserved_bind_local_thread(&listener.body, &listener.id, ctx);
    }
}

fn check_reserved_bind_local_thread(
    graph: &BlockGraph,
    block_id: &str,
    ctx: &mut ValidationCtx<'_>,
) {
    for node in &graph.nodes {
        if node.bind_local && node.result_var.as_deref().map(str::trim) == Some("thread") {
            ctx.error(
                "RESERVED_SHARED_VAR",
                format!(
                    "bind_local variable `thread` on node `{}` inside MissionFlow cannot overwrite reserved `thread` handle",
                    node.id
                ),
                Some(block_id),
                Some(&node.id),
                None,
            );
        }
    }
}

fn validate_listener_block(
    listener: &ListenerBlock,
    visible_labels: &HashSet<String>,
    parent_scope_vars: &ScopeVars,
    _reserved: bool,
    ctx: &mut ValidationCtx<'_>,
) {
    ctx.check_ident(&listener.name, "listener label", Some(&listener.id), None);
    if listener.auto_spawn {
        match listener.var_name.as_deref().map(str::trim) {
            None | Some("") => {
                ctx.error(
                    "DANGLING_LISTENER",
                    format!(
                        "auto_spawn listener `{}` requires a handle variable name to avoid immediate destruction",
                        listener.name
                    ),
                    Some(&listener.id),
                    None,
                    None,
                );
            }
            Some(var_name) => {
                ctx.check_writable_var_ident(
                    var_name,
                    "listener variable",
                    Some(&listener.id),
                    None,
                );
            }
        }
    }
    if listener.kind.is_event() {
        let missing = listener
            .event_name
            .as_deref()
            .is_none_or(|s| s.trim().is_empty());
        if missing {
            ctx.error(
                "MISSING_EVENT_NAME",
                format!(
                    "event listener `{}` ({:?}) requires a non-empty event_name",
                    listener.name, listener.kind
                ),
                Some(&listener.id),
                None,
                None,
            );
        }
    }
    validate_param_name_list(&listener.params, &listener.id, ctx);
    let mut lst_scope_vars = parent_scope_vars.clone();
    for p in &listener.params {
        lst_scope_vars.entry(p.clone()).or_insert(PortType::Any);
    }
    collect_declared_vars_from_graph(&listener.body, ctx.catalog, &mut lst_scope_vars);
    validate_block_graph(
        &listener.body,
        &listener.id,
        visible_labels,
        &lst_scope_vars,
        false,
        ctx,
    );
}

fn validate_param_name_list(params: &[String], block_id: &str, ctx: &mut ValidationCtx<'_>) {
    let mut seen = HashSet::new();
    for p in params {
        ctx.check_ident(p, "named parameter", Some(block_id), None);
        if !seen.insert(p.as_str()) {
            ctx.error(
                "DUPLICATE_PARAM_NAME",
                format!("duplicate parameter name `{p}` in block `{block_id}`"),
                Some(block_id),
                None,
                None,
            );
        }
    }
}

fn validate_block_graph(
    graph: &BlockGraph,
    block_id: &str,
    visible_labels: &HashSet<String>,
    scope_vars: &ScopeVars,
    allows_async_continuation: bool,
    ctx: &mut ValidationCtx<'_>,
) {
    let mut node_map: HashMap<&str, &Node> = HashMap::new();
    for node in &graph.nodes {
        if node_map.insert(node.id.as_str(), node).is_some() {
            ctx.error(
                "DUPLICATE_NODE_ID",
                format!("duplicate node id `{}` in block `{block_id}`", node.id),
                Some(block_id),
                Some(&node.id),
                None,
            );
        }
    }

    let mut edge_ids = HashSet::new();
    for edge in &graph.edges {
        if !edge_ids.insert(edge.id.as_str()) {
            ctx.error(
                "DUPLICATE_EDGE_ID",
                format!("duplicate edge id `{}` in block `{block_id}`", edge.id),
                Some(block_id),
                None,
                Some(&edge.id),
            );
        }
    }

    for node in &graph.nodes {
        validate_node(
            node,
            graph,
            &node_map,
            block_id,
            visible_labels,
            scope_vars,
            allows_async_continuation,
            ctx,
        );
    }

    validate_edges(graph, &node_map, block_id, ctx);
    detect_cycles(graph, EdgeKind::Flow, block_id, ctx);
    detect_cycles(graph, EdgeKind::Data, block_id, ctx);

    let flow_nodes: Vec<&Node> = graph
        .nodes
        .iter()
        .filter(|n| !n.is_auxiliary() && n.has_any_flow_port(ctx.catalog))
        .collect();
    if flow_nodes.is_empty() {
        return;
    }

    let has_incoming_flow: HashSet<&str> = graph
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::Flow)
        .map(|e| e.to.node.as_str())
        .collect();
    let entry_candidates: Vec<&Node> = flow_nodes
        .iter()
        .copied()
        .filter(|n| !has_incoming_flow.contains(n.id.as_str()))
        .collect();

    if entry_candidates.is_empty() {
        ctx.error(
            "NO_ENTRY_NODE",
            format!(
                "block `{block_id}` contains flow nodes but has no entry node without incoming flow edge"
            ),
            Some(block_id),
            None,
            None,
        );
        return;
    }

    if entry_candidates.len() > 1 {
        let ids = entry_candidates
            .iter()
            .map(|n| n.id.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        ctx.error(
            "MULTIPLE_ENTRY_NODES",
            format!("block `{block_id}` has multiple disconnected flow entries: {ids}"),
            Some(block_id),
            Some(&entry_candidates[1].id),
            None,
        );
        return;
    }

    let entry = entry_candidates[0];
    let mut visited_flow: HashSet<&str> = HashSet::new();
    let mut dominators: HashMap<&str, HashSet<&str>> = HashMap::new();
    let initial_doms: HashSet<&str> = HashSet::new();
    traverse_flow_tree(
        entry.id.as_str(),
        graph,
        &node_map,
        block_id,
        0,
        &initial_doms,
        &mut visited_flow,
        &mut dominators,
        ctx,
    );

    for node in &flow_nodes {
        if !visited_flow.contains(node.id.as_str()) {
            ctx.error(
                "UNREACHABLE_FLOW_NODE",
                format!(
                    "flow node `{}` in block `{block_id}` is unreachable from entry `{}`",
                    node.id, entry.id
                ),
                Some(block_id),
                Some(&node.id),
                None,
            );
        }
    }

    validate_flow_data_dominance(
        graph,
        &node_map,
        &visited_flow,
        &dominators,
        block_id,
        ctx,
    );
}

fn next_flow_target<'a>(graph: &'a BlockGraph, node_id: &str, port_id: &str) -> Option<&'a str> {
    graph
        .edges
        .iter()
        .find(|e| e.kind == EdgeKind::Flow && e.from.node == node_id && e.from.port == port_id)
        .map(|e| e.to.node.as_str())
}

#[allow(clippy::too_many_arguments)]
fn traverse_flow_tree<'a>(
    node_id: &'a str,
    graph: &'a BlockGraph,
    node_map: &HashMap<&'a str, &'a Node>,
    block_id: &str,
    loop_depth: usize,
    current_doms: &HashSet<&'a str>,
    visited_flow: &mut HashSet<&'a str>,
    dominators: &mut HashMap<&'a str, HashSet<&'a str>>,
    ctx: &mut ValidationCtx<'_>,
) {
    if !visited_flow.insert(node_id) {
        return;
    }
    dominators.insert(node_id, current_doms.clone());

    let Some(node) = node_map.get(node_id).copied() else {
        return;
    };

    if matches!(node.kind, NodeKind::Break) && loop_depth == 0 {
        ctx.warning(
            "BREAK_OUTSIDE_LOOP",
            format!("Break node `{}` in block `{block_id}` is outside any While/For loop", node.id),
            Some(block_id),
            Some(&node.id),
            None,
        );
    }

    if matches!(
        &node.kind,
        NodeKind::Macro { macro_id }
            if crate::graph::v3::lookup_macro_spec(macro_id)
                .is_some_and(|spec| spec.is_async_continuation)
    ) && loop_depth > 0
    {
        ctx.error(
            "ASYNC_MACRO_IN_LOOP",
            format!(
                "async continuation macro node `{}` in block `{block_id}` cannot be placed inside a While/For loop",
                node.id
            ),
            Some(block_id),
            Some(&node.id),
            None,
        );
    }

    let mut next_doms = current_doms.clone();
    next_doms.insert(node_id);

    match &node.kind {
        NodeKind::If { elseif_count } => {
            if let Some(t) = next_flow_target(graph, node_id, "out_true") {
                traverse_flow_tree(
                    t,
                    graph,
                    node_map,
                    block_id,
                    loop_depth,
                    &next_doms,
                    visited_flow,
                    dominators,
                    ctx,
                );
            }
            for i in 0..*elseif_count {
                let port = format!("elseif_{i}");
                if let Some(t) = next_flow_target(graph, node_id, &port) {
                    traverse_flow_tree(
                        t,
                        graph,
                        node_map,
                        block_id,
                        loop_depth,
                        &next_doms,
                        visited_flow,
                        dominators,
                        ctx,
                    );
                }
            }
            if let Some(t) = next_flow_target(graph, node_id, "out_false") {
                traverse_flow_tree(
                    t,
                    graph,
                    node_map,
                    block_id,
                    loop_depth,
                    &next_doms,
                    visited_flow,
                    dominators,
                    ctx,
                );
            }
            if let Some(t) = next_flow_target(graph, node_id, "out_next") {
                traverse_flow_tree(
                    t,
                    graph,
                    node_map,
                    block_id,
                    loop_depth,
                    &next_doms,
                    visited_flow,
                    dominators,
                    ctx,
                );
            }
        }
        NodeKind::While | NodeKind::For { .. } => {
            if let Some(t) = next_flow_target(graph, node_id, "out_body") {
                traverse_flow_tree(
                    t,
                    graph,
                    node_map,
                    block_id,
                    loop_depth + 1,
                    &next_doms,
                    visited_flow,
                    dominators,
                    ctx,
                );
            }
            if let Some(t) = next_flow_target(graph, node_id, "out_next") {
                traverse_flow_tree(
                    t,
                    graph,
                    node_map,
                    block_id,
                    loop_depth,
                    &next_doms,
                    visited_flow,
                    dominators,
                    ctx,
                );
            }
        }
        NodeKind::Break | NodeKind::Return { .. } => {}
        _ => {
            if let Some(t) = next_flow_target(graph, node_id, "out_flow") {
                traverse_flow_tree(
                    t,
                    graph,
                    node_map,
                    block_id,
                    loop_depth,
                    &next_doms,
                    visited_flow,
                    dominators,
                    ctx,
                );
            }
        }
    }
}

fn collect_direct_data_producers<'a>(
    node: &'a Node,
    graph: &'a BlockGraph,
    out: &mut Vec<&'a str>,
) {
    for edge in &graph.edges {
        if edge.kind == EdgeKind::Data && edge.to.node == node.id {
            out.push(edge.from.node.as_str());
        }
    }
    for val in node.params.values() {
        collect_param_ref_nodes(val, out);
    }
}

fn collect_param_ref_nodes<'a>(val: &'a ParamValue, out: &mut Vec<&'a str>) {
    match val {
        ParamValue::Ref { node, .. } => out.push(node.as_str()),
        ParamValue::Op(expr) => match expr.as_ref() {
            ParamExpr::Unary { operand, .. } => collect_param_ref_nodes(operand, out),
            ParamExpr::Binary { left, right, .. } => {
                collect_param_ref_nodes(left, out);
                collect_param_ref_nodes(right, out);
            }
            ParamExpr::Member { target, .. } => collect_param_ref_nodes(target, out),
            ParamExpr::Index { target, key } => {
                collect_param_ref_nodes(target, out);
                collect_param_ref_nodes(key, out);
            }
        },
        ParamValue::List(items) => {
            for item in items {
                collect_param_ref_nodes(item, out);
            }
        }
        ParamValue::Map(entries) => {
            for (_, v) in entries {
                collect_param_ref_nodes(v, out);
            }
        }
        ParamValue::Null | ParamValue::Var(_) | ParamValue::Expr(_) | ParamValue::Literal(_) => {}
    }
}

fn validate_flow_data_dominance<'a>(
    graph: &'a BlockGraph,
    node_map: &HashMap<&'a str, &'a Node>,
    visited_flow: &HashSet<&'a str>,
    dominators: &HashMap<&'a str, HashSet<&'a str>>,
    block_id: &str,
    ctx: &mut ValidationCtx<'_>,
) {
    for &consumer_id in visited_flow {
        let Some(consumer) = node_map.get(consumer_id).copied() else {
            continue;
        };
        let Some(doms) = dominators.get(consumer_id) else {
            continue;
        };

        let mut stack = Vec::new();
        collect_direct_data_producers(consumer, graph, &mut stack);
        let mut seen_upstream: HashSet<&str> = HashSet::new();
        let mut reported_producers: HashSet<&str> = HashSet::new();

        while let Some(prod_id) = stack.pop() {
            if prod_id == consumer_id || !seen_upstream.insert(prod_id) {
                continue;
            }
            let Some(prod_node) = node_map.get(prod_id).copied() else {
                continue;
            };
            if !prod_node.is_auxiliary() && prod_node.has_any_flow_port(ctx.catalog) {
                if !doms.contains(prod_id) && reported_producers.insert(prod_id) {
                    ctx.error(
                        "INVALID_DATA_FLOW_ORDER",
                        format!(
                            "flow node `{consumer_id}` in block `{block_id}` consumes output from `{prod_id}`, which does not dominate it (possible cross-branch leak or use-before-definition)"
                        ),
                        Some(block_id),
                        Some(consumer_id),
                        None,
                    );
                }
            } else {
                collect_direct_data_producers(prod_node, graph, &mut stack);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_node(
    node: &Node,
    graph: &BlockGraph,
    node_map: &HashMap<&str, &Node>,
    block_id: &str,
    visible_labels: &HashSet<String>,
    scope_vars: &ScopeVars,
    allows_async_continuation: bool,
    ctx: &mut ValidationCtx<'_>,
) {
    if let Some(res_var) = &node.result_var {
        ctx.check_writable_var_ident(res_var, "result variable", Some(block_id), Some(&node.id));
    }

    if node.bind_local {
        let supports_bind_local = match &node.kind {
            NodeKind::ApiCall { api_id } => ctx.catalog.get(api_id).is_some_and(|e| e.is_flow),
            NodeKind::MethodCall { .. } => node.has_any_flow_port(ctx.catalog),
            NodeKind::SpawnThread { .. } | NodeKind::SpawnListener { .. } => true,
            _ => false,
        };
        if !supports_bind_local {
            ctx.error(
                "INVALID_BIND_LOCAL",
                format!(
                    "node `{}` does not support `bind_local` (only flow ApiCall/MethodCall/SpawnThread/SpawnListener are supported)",
                    node.id
                ),
                Some(block_id),
                Some(&node.id),
                None,
            );
        } else if node
            .result_var
            .as_deref()
            .map(str::trim)
            .is_none_or(str::is_empty)
        {
            ctx.error(
                "BIND_LOCAL_MISSING_RESULT_VAR",
                format!(
                    "node `{}` with `bind_local: true` requires a non-empty `result_var`",
                    node.id
                ),
                Some(block_id),
                Some(&node.id),
                None,
            );
        }
    }

    match &node.kind {
        NodeKind::For { var } => {
            ctx.check_writable_var_ident(var, "for loop variable", Some(block_id), Some(&node.id));
        }
        NodeKind::GlobalVar { name, is_write } => {
            if *is_write {
                ctx.check_writable_var_ident(name, "global variable", Some(block_id), Some(&node.id));
            } else {
                ctx.check_ident(name, "global variable", Some(block_id), Some(&node.id));
            }
        }
        NodeKind::LocalVar { name, is_write } => {
            if *is_write {
                ctx.check_writable_var_ident(name, "local variable", Some(block_id), Some(&node.id));
            } else {
                ctx.check_ident(name, "local variable", Some(block_id), Some(&node.id));
            }
        }
        NodeKind::SetVar { target, .. } => {
            validate_lvalue_target(target, block_id, &node.id, ctx);
        }
        NodeKind::ApiCall { api_id } => match ctx.catalog.get(api_id) {
            None => {
                ctx.error(
                    "UNKNOWN_API_ID",
                    format!("unknown ApiCatalog id `{api_id}` on node `{}`", node.id),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
            }
            Some(entry) if matches!(entry.entry_kind, ApiEntryKind::Method(_)) => {
                ctx.error(
                    "METHOD_IN_API_CALL",
                    format!(
                        "ApiCall node `{}` cannot invoke object method `{api_id}` ({}); use MethodCall instead",
                        node.id, entry.code_name
                    ),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
            }
            Some(entry) => {
                validate_required_entry_params(node, graph, entry, block_id, ctx);
                validate_unknown_entry_params(node, graph, entry, block_id, false, ctx);
            }
        },
        NodeKind::MethodCall {
            object_type,
            method,
        } => {
            let is_thread_obj = object_type.as_deref() == Some("Thread");
            if !is_thread_obj {
                let has_target_edge = has_incoming_data_edge(graph, &node.id, "target");
                let has_target_param = node
                    .params
                    .get("target")
                    .is_some_and(|v| !matches!(v, ParamValue::Null));
                if !has_target_edge && !has_target_param {
                    ctx.error(
                        "MISSING_METHOD_TARGET",
                        format!(
                            "MethodCall node `{}` ({}) requires a `target` object edge or parameter",
                            node.id, method
                        ),
                        Some(block_id),
                        Some(&node.id),
                        None,
                    );
                }
            }

            if method == "Destroy" {
                ctx.error(
                    "FORBIDDEN_METHOD_DESTROY",
                    "official .code has no .Destroy() method; release references by assigning null"
                        .to_string(),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
            } else if !is_valid_code_ident(method) {
                ctx.error(
                    "INVALID_IDENTIFIER",
                    format!("method name `{method}` is not a valid .code identifier"),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
            } else if let Some(obj) = object_type {
                let matches: Vec<&ApiEntry> = ctx
                    .catalog
                    .methods_for_object(obj)
                    .into_iter()
                    .filter(|e| e.code_name == *method)
                    .collect();
                if matches.is_empty() {
                    if obj != "Thread" {
                        ctx.error(
                            "UNKNOWN_OBJECT_METHOD",
                            format!("object `{obj}` has no official method `{method}`"),
                            Some(block_id),
                            Some(&node.id),
                            None,
                        );
                    }
                } else if let Some(best) = select_best_method_overload(node, graph, &matches) {
                    validate_required_entry_params(node, graph, best, block_id, ctx);
                    validate_unknown_entry_params(node, graph, best, block_id, true, ctx);
                }
            }
        }
        NodeKind::Goto {
            thread_expr,
            target_label,
        } => {
            let has_custom_thread = has_incoming_data_edge(graph, &node.id, "thread")
                || node
                    .params
                    .get("thread")
                    .is_some_and(|v| !matches!(v, ParamValue::Null));
            let is_current_thread = !has_custom_thread
                && matches!(
                    thread_expr.as_deref().map(str::trim),
                    None | Some("") | Some("thread") | Some("_this")
                );

            if let Some(label) = target_label {
                ctx.check_ident(label, "goto target label", Some(block_id), Some(&node.id));
                if is_current_thread
                    && is_valid_code_ident(label)
                    && !visible_labels.contains(label)
                    && !ctx.symbols.contains_top_level(label)
                {
                    ctx.error(
                        "UNRESOLVED_LABEL",
                        format!("goto target label `{label}` not found in current scope or project"),
                        Some(block_id),
                        Some(&node.id),
                        None,
                    );
                }
            } else {
                let has_param = node
                    .params
                    .get("label")
                    .is_some_and(|v| !matches!(v, ParamValue::Null));
                let has_edge = has_incoming_data_edge(graph, &node.id, "label");
                if !has_param && !has_edge {
                    ctx.error(
                        "MISSING_GOTO_LABEL",
                        format!(
                            "Goto node `{}` requires target_label or `label` parameter/edge",
                            node.id
                        ),
                        Some(block_id),
                        Some(&node.id),
                        None,
                    );
                }
            }
        }
        NodeKind::SpawnThread { target_label } => {
            validate_spawn_label(
                target_label.as_deref(),
                node,
                graph,
                visible_labels,
                block_id,
                ctx,
            );
        }
        NodeKind::SpawnListener {
            listener_kind,
            target_label,
            event_name,
        } => {
            validate_spawn_label(
                target_label.as_deref(),
                node,
                graph,
                visible_labels,
                block_id,
                ctx,
            );
            if listener_kind.is_event() {
                let has_static = event_name
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty());
                let has_param = node
                    .params
                    .get("event_name")
                    .is_some_and(|v| !matches!(v, ParamValue::Null));
                let has_edge = has_incoming_data_edge(graph, &node.id, "event_name");
                if !has_static && !has_param && !has_edge {
                    ctx.error(
                        "MISSING_EVENT_NAME",
                        format!(
                            "SpawnListener node `{}` ({:?}) requires non-empty event_name",
                            node.id, listener_kind
                        ),
                        Some(block_id),
                        Some(&node.id),
                        None,
                    );
                }
            }
            let has_handle = node
                .result_var
                .as_deref()
                .map(str::trim)
                .is_some_and(|s| !s.is_empty())
                || has_output_consumer(graph, &node.id, "out_listener");
            if !has_handle {
                ctx.error(
                    "DANGLING_LISTENER",
                    format!(
                        "SpawnListener node `{}` must assign `result_var` or connect `out_listener` to avoid immediate reference-count destruction",
                        node.id
                    ),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
            }
        }
        NodeKind::LiteralOrExpr { value_type } => {
            if !value_type.is_data() {
                ctx.error(
                    "INVALID_LITERAL_TYPE",
                    format!(
                        "LiteralOrExpr node `{}` must use a data PortType, got {:?}",
                        node.id, value_type
                    ),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
            }
        }
        NodeKind::StateQuery {
            query: StateQueryKind::StatePath { path },
        } => {
            let trimmed = path.trim();
            if !trimmed.is_empty() && !is_valid_member_or_index_path(trimmed) {
                ctx.error(
                    "INVALID_STATE_PATH",
                    format!("StatePath query `{path}` has invalid or empty path segment"),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
            }
        }
        NodeKind::Macro { macro_id } => {
            if let Some(spec) = crate::graph::v3::lookup_macro_spec(macro_id) {
                if spec.is_async_continuation && !allows_async_continuation {
                    ctx.error(
                        "INVALID_ASYNC_MACRO_CONTEXT",
                        format!(
                            "async continuation macro `{macro_id}` on node `{}` is only allowed inside MissionFlow phase bodies without local_listeners/local_functions (split into a separate phase or move listeners to flow.local_listeners) or in a phase-less flow init_body",
                            node.id
                        ),
                        Some(block_id),
                        Some(&node.id),
                        None,
                    );
                }
                for param in spec.params {
                    if param.required
                        && !has_incoming_data_edge(graph, &node.id, param.name)
                        && !node
                            .params
                            .get(param.name)
                            .is_some_and(|v| !matches!(v, ParamValue::Null))
                    {
                        ctx.error(
                            "MISSING_REQUIRED_PARAM",
                            format!(
                                "macro `{macro_id}` on node `{}` requires parameter `{}`",
                                node.id, param.name
                            ),
                            Some(block_id),
                            Some(&node.id),
                            None,
                        );
                    }
                }
                for param_key in node.params.keys() {
                    if let Some(p_spec) = spec.params.iter().find(|p| p.name == param_key) {
                        if let Some(val) = node.params.get(param_key)
                            && matches!(val, ParamValue::Literal(_))
                        {
                            let lit_ty = infer_standalone_param_type(val, scope_vars);
                            if lit_ty != PortType::Any
                                && !PortType::is_compatible(lit_ty, p_spec.port_type)
                            {
                                ctx.error(
                                    "TYPE_MISMATCH",
                                    format!(
                                        "macro `{macro_id}` parameter `{param_key}` on node `{}` expects {:?}, got {lit_ty:?}",
                                        node.id, p_spec.port_type
                                    ),
                                    Some(block_id),
                                    Some(&node.id),
                                    None,
                                );
                            }
                        }
                    } else {
                        ctx.error(
                            "UNKNOWN_PARAM",
                            format!(
                                "macro `{macro_id}` on node `{}` does not accept parameter `{param_key}`",
                                node.id
                            ),
                            Some(block_id),
                            Some(&node.id),
                            None,
                        );
                    }
                }
            } else {
                ctx.error(
                    "UNKNOWN_MACRO",
                    format!("unknown macro `{macro_id}` on node `{}`", node.id),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
            }
        }
        NodeKind::If { .. }
        | NodeKind::While
        | NodeKind::Break
        | NodeKind::Return { .. }
        | NodeKind::RawCode { .. }
        | NodeKind::StateQuery { .. }
        | NodeKind::Comment { .. }
        | NodeKind::Group { .. } => {}
    }

    for (param_key, param_val) in &node.params {
        validate_param_value(
            node,
            graph,
            param_key,
            param_val,
            node_map,
            block_id,
            false,
            None,
            scope_vars,
            ctx,
        );
    }
}

fn validate_required_entry_params(
    node: &Node,
    graph: &BlockGraph,
    entry: &ApiEntry,
    block_id: &str,
    ctx: &mut ValidationCtx<'_>,
) {
    for spec in &entry.params {
        if spec.required && spec.default.is_none() {
            let has_edge = has_incoming_data_edge(graph, &node.id, &spec.name);
            let has_param = node
                .params
                .get(&spec.name)
                .is_some_and(|v| !matches!(v, ParamValue::Null));
            if !has_edge && !has_param {
                ctx.error(
                    "MISSING_REQUIRED_PARAM",
                    format!(
                        "node `{}` ({}) is missing required parameter `{}`",
                        node.id, entry.code_name, spec.name
                    ),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
            }
        }
    }
}

fn validate_unknown_entry_params(
    node: &Node,
    graph: &BlockGraph,
    entry: &ApiEntry,
    block_id: &str,
    skip_target: bool,
    ctx: &mut ValidationCtx<'_>,
) {
    let allowed: HashSet<&str> = entry.params.iter().map(|p| p.name.as_str()).collect();
    let provided: BTreeSet<&str> = node
        .params
        .keys()
        .map(String::as_str)
        .chain(
            graph
                .edges
                .iter()
                .filter(|e| e.kind == EdgeKind::Data && e.to.node == node.id)
                .map(|e| e.to.port.as_str()),
        )
        .filter(|k| !(skip_target && *k == "target"))
        .collect();

    for key in provided {
        if !allowed.contains(key) {
            ctx.error(
                "UNKNOWN_PARAM",
                format!(
                    "node `{}` ({}) does not accept unknown parameter `{key}`",
                    node.id, entry.code_name
                ),
                Some(block_id),
                Some(&node.id),
                None,
            );
        }
    }
}

/// 根据入参键集合与必填匹配度为 `MethodCall` 挑选最佳官方重载
pub fn select_best_method_overload<'a>(
    node: &Node,
    graph: &BlockGraph,
    matches: &[&'a ApiEntry],
) -> Option<&'a ApiEntry> {
    if matches.is_empty() {
        return None;
    }
    if matches.len() == 1 {
        return Some(matches[0]);
    }

    let provided_keys: HashSet<&str> = node
        .params
        .keys()
        .map(String::as_str)
        .chain(
            graph
                .edges
                .iter()
                .filter(|e| e.kind == EdgeKind::Data && e.to.node == node.id)
                .map(|e| e.to.port.as_str()),
        )
        .filter(|k| *k != "target")
        .collect();

    matches
        .iter()
        .copied()
        .max_by_key(|entry| {
            let entry_param_names: HashSet<&str> =
                entry.params.iter().map(|p| p.name.as_str()).collect();
            let matched_count = provided_keys
                .iter()
                .filter(|k| entry_param_names.contains(**k))
                .count();
            let all_provided_fit = provided_keys
                .iter()
                .all(|k| entry_param_names.contains(*k));
            let missing_required = entry
                .params
                .iter()
                .filter(|p| p.required && !provided_keys.contains(p.name.as_str()))
                .count();
            let zero_arg_bonus = usize::from(provided_keys.is_empty() && entry.params.is_empty());
            let not_zero_arg_discard = !(!provided_keys.is_empty() && entry.params.is_empty());
            (
                all_provided_fit,
                zero_arg_bonus,
                not_zero_arg_discard,
                matched_count,
                usize::MAX - missing_required,
                usize::MAX - entry.params.len(),
            )
        })
}

fn split_ident_prefix(s: &str) -> (&str, &str) {
    let ident_len = s
        .char_indices()
        .take_while(|(_, ch)| ch.is_ascii_alphanumeric() || *ch == '_')
        .last()
        .map_or(0, |(idx, ch)| idx + ch.len_utf8());
    s.split_at(ident_len)
}

fn validate_path_suffix(mut rest: &str) -> std::result::Result<(), String> {
    while !rest.is_empty() {
        if let Some(after_dot) = rest.strip_prefix('.') {
            let (seg, next_rest) = split_ident_prefix(after_dot);
            if seg.is_empty() || !is_valid_code_ident(seg) {
                return Err("has invalid member segment after `.`".to_string());
            }
            rest = next_rest;
        } else if let Some(after_open) = rest.strip_prefix('[') {
            let Some(close_rel) = find_matching_bracket(after_open) else {
                return Err("has unclosed `[` bracket".to_string());
            };
            if after_open[..close_rel].trim().is_empty() {
                return Err("has empty index `[]`".to_string());
            }
            rest = &after_open[close_rel + 1..];
        } else {
            return Err(format!("contains invalid syntax near `{rest}`"));
        }
    }
    Ok(())
}

fn is_valid_member_or_index_path(path: &str) -> bool {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed.contains('\n') || trimmed.contains('\r') {
        return false;
    }
    let (root, rest) = split_ident_prefix(trimmed);
    is_valid_code_ident(root) && validate_path_suffix(rest).is_ok()
}

fn validate_lvalue_target(
    target: &str,
    block_id: &str,
    node_id: &str,
    ctx: &mut ValidationCtx<'_>,
) {
    let trimmed = target.trim();
    if trimmed.is_empty() || trimmed.contains('\n') || trimmed.contains('\r') {
        ctx.error(
            "INVALID_LVALUE",
            format!("SetVar node `{node_id}` has invalid or empty assignment target `{target}`"),
            Some(block_id),
            Some(node_id),
            None,
        );
        return;
    }

    let (root, rest) = split_ident_prefix(trimmed);
    if !is_valid_code_ident(root) {
        ctx.error(
            "INVALID_IDENTIFIER",
            format!("SetVar target root `{root}` is not a valid .code identifier"),
            Some(block_id),
            Some(node_id),
            None,
        );
        return;
    }
    if READONLY_GLOBALS.contains(&root) {
        ctx.error(
            "READONLY_GLOBAL_WRITE",
            format!("SetVar node `{node_id}` cannot assign to read-only built-in global `{root}`"),
            Some(block_id),
            Some(node_id),
            None,
        );
        return;
    }

    if let Err(reason) = validate_path_suffix(rest) {
        ctx.error(
            "INVALID_LVALUE",
            format!("SetVar target `{target}` {reason}"),
            Some(block_id),
            Some(node_id),
            None,
        );
    }
}

fn find_matching_bracket(s: &str) -> Option<usize> {
    let mut depth: usize = 1;
    let mut in_quote: Option<char> = None;
    let mut escaped = false;

    for (idx, ch) in s.char_indices() {
        if let Some(q) = in_quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                in_quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => in_quote = Some(ch),
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

fn validate_spawn_label(
    static_label: Option<&str>,
    node: &Node,
    graph: &BlockGraph,
    visible_labels: &HashSet<String>,
    block_id: &str,
    ctx: &mut ValidationCtx<'_>,
) {
    if let Some(label) = static_label {
        ctx.check_ident(label, "spawn target label", Some(block_id), Some(&node.id));
        if is_valid_code_ident(label) {
            let resolved =
                visible_labels.contains(label) || ctx.symbols.contains_top_level(label);
            if !resolved {
                ctx.error(
                    "UNRESOLVED_LABEL",
                    format!("spawn target label `{label}` not found in visible scope or project"),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
            }
        }
        return;
    }

    let has_param = node
        .params
        .get("label")
        .is_some_and(|v| !matches!(v, ParamValue::Null));
    let has_edge = has_incoming_data_edge(graph, &node.id, "label");
    if !has_param && !has_edge {
        ctx.error(
            "MISSING_SPAWN_LABEL",
            format!("spawn node `{}` requires target_label or `label` parameter/edge", node.id),
            Some(block_id),
            Some(&node.id),
            None,
        );
    }
}

fn has_incoming_data_edge(graph: &BlockGraph, node_id: &str, port_id: &str) -> bool {
    graph.edges.iter().any(|e| {
        e.kind == EdgeKind::Data && e.to.node == node_id && e.to.port == port_id
    })
}

fn has_output_consumer(graph: &BlockGraph, node_id: &str, port_id: &str) -> bool {
    graph.edges.iter().any(|e| {
        e.kind == EdgeKind::Data && e.from.node == node_id && e.from.port == port_id
    }) || graph.nodes.iter().any(|n| {
        n.id != node_id
            && n.params
                .values()
                .any(|val| param_contains_ref(val, node_id, port_id))
    })
}

fn param_contains_ref(val: &ParamValue, target_node: &str, target_port: &str) -> bool {
    match val {
        ParamValue::Ref { node, port } => node == target_node && port == target_port,
        ParamValue::Op(expr) => match expr.as_ref() {
            ParamExpr::Unary { operand, .. } => {
                param_contains_ref(operand, target_node, target_port)
            }
            ParamExpr::Binary { left, right, .. } => {
                param_contains_ref(left, target_node, target_port)
                    || param_contains_ref(right, target_node, target_port)
            }
            ParamExpr::Member { target, .. } => {
                param_contains_ref(target, target_node, target_port)
            }
            ParamExpr::Index { target, key } => {
                param_contains_ref(target, target_node, target_port)
                    || param_contains_ref(key, target_node, target_port)
            }
        },
        ParamValue::List(items) => items
            .iter()
            .any(|item| param_contains_ref(item, target_node, target_port)),
        ParamValue::Map(entries) => entries
            .iter()
            .any(|(_, v)| param_contains_ref(v, target_node, target_port)),
        ParamValue::Null | ParamValue::Var(_) | ParamValue::Expr(_) | ParamValue::Literal(_) => {
            false
        }
    }
}

fn find_catalog_param_spec<'a>(
    node: &Node,
    graph: &BlockGraph,
    param_key: &str,
    catalog: &'a ApiCatalog,
) -> Option<&'a ApiParamSpec> {
    match &node.kind {
        NodeKind::ApiCall { api_id } => catalog
            .get(api_id)?
            .params
            .iter()
            .find(|p| p.name == param_key),
        NodeKind::MethodCall {
            object_type: Some(obj),
            method,
        } => {
            let matches: Vec<&ApiEntry> = catalog
                .methods_for_object(obj)
                .into_iter()
                .filter(|e| e.code_name == *method)
                .collect();
            let best = select_best_method_overload(node, graph, &matches)?;
            best.params.iter().find(|p| p.name == param_key)
        }
        _ => None,
    }
}

fn is_expanded_named_map_param(
    node: &Node,
    graph: &BlockGraph,
    param_key: &str,
    catalog: &ApiCatalog,
) -> bool {
    if let Some(spec) = find_catalog_param_spec(node, graph, param_key, catalog) {
        return spec.arg_style == ArgStyle::ExpandedNamedMap;
    }
    matches!(
        &node.kind,
        NodeKind::Goto { .. }
            | NodeKind::SpawnThread { .. }
            | NodeKind::SpawnListener { .. }
            | NodeKind::MethodCall { .. }
    ) && param_key == "params"
}

fn check_object_type_compatibility(
    from_obj: Option<&str>,
    from_type: PortType,
    to_obj: Option<&str>,
    to_type: PortType,
) -> Option<(&'static str, String)> {
    if let (Some(f), Some(t)) = (from_obj, to_obj)
        && f != t
        && t != "Common"
        && to_type != PortType::Any
        && from_type != PortType::Any
    {
        return Some((
            "OBJECT_TYPE_MISMATCH",
            format!("object type mismatch: `{f}` -> `{t}`"),
        ));
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn validate_param_value(
    node: &Node,
    graph: &BlockGraph,
    param_key: &str,
    value: &ParamValue,
    node_map: &HashMap<&str, &Node>,
    block_id: &str,
    is_nested: bool,
    variadic_element_spec: Option<&ApiParamSpec>,
    scope_vars: &ScopeVars,
    ctx: &mut ValidationCtx<'_>,
) {
    if !is_nested
        && is_expanded_named_map_param(node, graph, param_key, ctx.catalog)
        && !matches!(value, ParamValue::Null | ParamValue::Map(_))
    {
        ctx.error(
            "INVALID_EXPANDED_MAP",
            format!(
                "expanded named parameter `{param_key}` on node `{}` requires Map or Null",
                node.id
            ),
            Some(block_id),
            Some(&node.id),
            None,
        );
        return;
    }

    match value {
        ParamValue::Expr(raw) => {
            if let Err((code, msg)) = validate_inline_expr_syntax(raw) {
                ctx.error(
                    code,
                    format!("param `{param_key}` on node `{}`: {msg}", node.id),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
            }
        }
        ParamValue::Var(name) => {
            ctx.check_ident(name, "variable reference", Some(block_id), Some(&node.id));
            if !is_valid_code_ident(name) {
                return;
            }
            if let Some(&var_type) = scope_vars.get(name) {
                if !is_nested
                    && let Some(target_port) = node.find_input_port(ctx.catalog, param_key)
                    && !PortType::is_compatible(var_type, target_port.port_type)
                {
                    ctx.error(
                        "TYPE_MISMATCH",
                        format!(
                            "param `{param_key}` on node `{}` expects {:?}, got variable `{name}` ({:?})",
                            node.id, target_port.port_type, var_type
                        ),
                        Some(block_id),
                        Some(&node.id),
                        None,
                    );
                }
            } else {
                ctx.warning(
                    "UNDECLARED_VAR",
                    format!(
                        "param `{param_key}` on node `{}` references `{name}` without static declaration in current scope",
                        node.id
                    ),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
            }
        }
        ParamValue::Op(expr) => {
            match expr.as_ref() {
                ParamExpr::Unary { operand, .. } => validate_param_value(
                    node,
                    graph,
                    param_key,
                    operand,
                    node_map,
                    block_id,
                    true,
                    None,
                    scope_vars,
                    ctx,
                ),
                ParamExpr::Binary { left, right, .. } => {
                    validate_param_value(
                        node,
                        graph,
                        param_key,
                        left,
                        node_map,
                        block_id,
                        true,
                        None,
                        scope_vars,
                        ctx,
                    );
                    validate_param_value(
                        node,
                        graph,
                        param_key,
                        right,
                        node_map,
                        block_id,
                        true,
                        None,
                        scope_vars,
                        ctx,
                    );
                }
                ParamExpr::Member { target, field } => {
                    ctx.check_ident(field, "member field", Some(block_id), Some(&node.id));
                    validate_param_value(
                        node,
                        graph,
                        param_key,
                        target,
                        node_map,
                        block_id,
                        true,
                        None,
                        scope_vars,
                        ctx,
                    );
                }
                ParamExpr::Index { target, key } => {
                    validate_param_value(
                        node,
                        graph,
                        param_key,
                        target,
                        node_map,
                        block_id,
                        true,
                        None,
                        scope_vars,
                        ctx,
                    );
                    validate_param_value(
                        node,
                        graph,
                        param_key,
                        key,
                        node_map,
                        block_id,
                        true,
                        None,
                        scope_vars,
                        ctx,
                    );
                }
            }
            if !is_nested
                && let Some(target_port) = node.find_input_port(ctx.catalog, param_key)
            {
                let inferred = infer_standalone_param_type(value, scope_vars);
                if inferred != PortType::Any && !PortType::is_compatible(inferred, target_port.port_type)
                {
                    ctx.error(
                        "TYPE_MISMATCH",
                        format!(
                            "param `{param_key}` on node `{}` expects {:?}, got structured expression ({inferred:?})",
                            node.id, target_port.port_type
                        ),
                        Some(block_id),
                        Some(&node.id),
                        None,
                    );
                }
            }
        }
        ParamValue::Ref {
            node: ref_node_id,
            port: ref_port_id,
        } => {
            if ref_node_id == &node.id {
                ctx.error(
                    "SELF_REFERENCE",
                    format!("param `{param_key}` on node `{}` references itself", node.id),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
                return;
            }
            let Some(source_node) = node_map.get(ref_node_id.as_str()) else {
                ctx.error(
                    "MISSING_REF_NODE",
                    format!(
                        "param `{param_key}` on node `{}` references missing node `{ref_node_id}`",
                        node.id
                    ),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
                return;
            };
            let Some(source_port) = source_node.find_output_port(ctx.catalog, ref_port_id) else {
                ctx.error(
                    "MISSING_REF_PORT",
                    format!(
                        "param `{param_key}` on node `{}` references missing output port `{ref_node_id}.{ref_port_id}`",
                        node.id
                    ),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
                return;
            };
            if !source_port.port_type.is_data() {
                ctx.error(
                    "EDGE_KIND_MISMATCH",
                    format!(
                        "param `{param_key}` on node `{}` references non-data port `{ref_node_id}.{ref_port_id}`",
                        node.id
                    ),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
                return;
            }
            if !is_nested {
                if let Some(target_port) = node.find_input_port(ctx.catalog, param_key) {
                    if !PortType::is_compatible(source_port.port_type, target_port.port_type) {
                        ctx.error(
                            "TYPE_MISMATCH",
                            format!(
                                "param `{param_key}` on node `{}` expects {:?}, got {:?}",
                                node.id, target_port.port_type, source_port.port_type
                            ),
                            Some(block_id),
                            Some(&node.id),
                            None,
                        );
                    } else if let Some((code, msg)) = check_object_type_compatibility(
                        source_port.object_type.as_deref(),
                        source_port.port_type,
                        target_port.object_type.as_deref(),
                        target_port.port_type,
                    ) {
                        ctx.error(
                            code,
                            format!("param `{param_key}` on node `{}` {msg}", node.id),
                            Some(block_id),
                            Some(&node.id),
                            None,
                        );
                    }
                }
            } else if let Some(elem_spec) = variadic_element_spec
                && !matches!(elem_spec.param_type, ApiParamType::Any | ApiParamType::List)
            {
                let expected_type = PortType::from_api_param_type(elem_spec.param_type);
                if !PortType::is_compatible(source_port.port_type, expected_type) {
                    ctx.error(
                        "TYPE_MISMATCH",
                        format!(
                            "variadic item in `{param_key}` on node `{}` expects {:?}, got {:?}",
                            node.id, expected_type, source_port.port_type
                        ),
                        Some(block_id),
                        Some(&node.id),
                        None,
                    );
                } else if let Some((code, msg)) = check_object_type_compatibility(
                    source_port.object_type.as_deref(),
                    source_port.port_type,
                    elem_spec.object_type.as_deref(),
                    expected_type,
                ) {
                    ctx.error(
                        code,
                        format!("variadic item in `{param_key}` on node `{}` {msg}", node.id),
                        Some(block_id),
                        Some(&node.id),
                        None,
                    );
                }
            }
        }
        ParamValue::List(items) => {
            let elem_spec = if !is_nested {
                find_catalog_param_spec(node, graph, param_key, ctx.catalog)
                    .filter(|spec| spec.arg_style == ArgStyle::VariadicPositional)
            } else {
                None
            };
            for item in items {
                validate_param_value(
                    node,
                    graph,
                    param_key,
                    item,
                    node_map,
                    block_id,
                    true,
                    elem_spec,
                    scope_vars,
                    ctx,
                );
            }
        }
        ParamValue::Map(entries) => {
            let mut seen_keys = HashSet::new();
            for (k, v) in entries {
                if !is_valid_code_ident(k) {
                    ctx.error(
                        "INVALID_IDENTIFIER",
                        format!(
                            "map key `{k}` in param `{param_key}` on node `{}` is not a valid .code identifier",
                            node.id
                        ),
                        Some(block_id),
                        Some(&node.id),
                        None,
                    );
                } else if !seen_keys.insert(k.as_str()) {
                    ctx.error(
                        "DUPLICATE_MAP_KEY",
                        format!(
                            "duplicate map key `{k}` in param `{param_key}` on node `{}`",
                            node.id
                        ),
                        Some(block_id),
                        Some(&node.id),
                        None,
                    );
                }
                validate_param_value(
                    node,
                    graph,
                    param_key,
                    v,
                    node_map,
                    block_id,
                    true,
                    None,
                    scope_vars,
                    ctx,
                );
            }
        }
        ParamValue::Null | ParamValue::Literal(_) => {}
    }
}

fn validate_edges(
    graph: &BlockGraph,
    node_map: &HashMap<&str, &Node>,
    block_id: &str,
    ctx: &mut ValidationCtx<'_>,
) {
    let mut data_in_counts: HashMap<(&str, &str), usize> = HashMap::new();
    let mut flow_in_counts: HashMap<&str, usize> = HashMap::new();
    let mut flow_out_counts: HashMap<(&str, &str), usize> = HashMap::new();

    for edge in &graph.edges {
        validate_single_edge(
            edge,
            node_map,
            block_id,
            &mut data_in_counts,
            &mut flow_in_counts,
            &mut flow_out_counts,
            ctx,
        );
    }

    for ((node_id, port_id), count) in data_in_counts {
        if count > 1 {
            ctx.error(
                "MULTIPLE_DATA_INPUTS",
                format!("data input port `{node_id}.{port_id}` has {count} incoming edges (max 1)"),
                Some(block_id),
                Some(node_id),
                None,
            );
        }
    }

    for (node_id, count) in flow_in_counts {
        if count > 1 {
            ctx.error(
                "MULTIPLE_FLOW_INPUTS",
                format!("flow node `{node_id}` has {count} incoming flow edges (max 1; structured control flow forbids branch merges)"),
                Some(block_id),
                Some(node_id),
                None,
            );
        }
    }

    for ((node_id, port_id), count) in flow_out_counts {
        if count > 1 {
            ctx.error(
                "MULTIPLE_FLOW_OUTPUTS",
                format!("flow output port `{node_id}.{port_id}` has {count} outgoing edges (max 1)"),
                Some(block_id),
                Some(node_id),
                None,
            );
        }
    }
}

fn validate_single_edge<'a>(
    edge: &'a Edge,
    node_map: &HashMap<&str, &Node>,
    block_id: &str,
    data_in_counts: &mut HashMap<(&'a str, &'a str), usize>,
    flow_in_counts: &mut HashMap<&'a str, usize>,
    flow_out_counts: &mut HashMap<(&'a str, &'a str), usize>,
    ctx: &mut ValidationCtx<'_>,
) {
    if edge.from.node == edge.to.node {
        ctx.error(
            "SELF_LOOP_EDGE",
            format!("edge `{}` forms a self-loop on node `{}`", edge.id, edge.from.node),
            Some(block_id),
            Some(&edge.from.node),
            Some(&edge.id),
        );
        return;
    }

    let Some(from_node) = node_map.get(edge.from.node.as_str()) else {
        ctx.error(
            "MISSING_ENDPOINT",
            format!("edge `{}` source node `{}` not found", edge.id, edge.from.node),
            Some(block_id),
            None,
            Some(&edge.id),
        );
        return;
    };
    let Some(to_node) = node_map.get(edge.to.node.as_str()) else {
        ctx.error(
            "MISSING_ENDPOINT",
            format!("edge `{}` target node `{}` not found", edge.id, edge.to.node),
            Some(block_id),
            None,
            Some(&edge.id),
        );
        return;
    };

    let Some(from_port) = from_node.find_output_port(ctx.catalog, &edge.from.port) else {
        ctx.error(
            "MISSING_PORT",
            format!(
                "edge `{}` source port `{}.{}` not found",
                edge.id, edge.from.node, edge.from.port
            ),
            Some(block_id),
            Some(&edge.from.node),
            Some(&edge.id),
        );
        return;
    };
    let Some(to_port) = to_node.find_input_port(ctx.catalog, &edge.to.port) else {
        ctx.error(
            "MISSING_PORT",
            format!(
                "edge `{}` target port `{}.{}` not found",
                edge.id, edge.to.node, edge.to.port
            ),
            Some(block_id),
            Some(&edge.to.node),
            Some(&edge.id),
        );
        return;
    };

    match edge.kind {
        EdgeKind::Flow => {
            if from_port.port_type != PortType::Flow || to_port.port_type != PortType::Flow {
                ctx.error(
                    "EDGE_KIND_MISMATCH",
                    format!(
                        "flow edge `{}` connects non-flow port ({:?} -> {:?})",
                        edge.id, from_port.port_type, to_port.port_type
                    ),
                    Some(block_id),
                    Some(&edge.from.node),
                    Some(&edge.id),
                );
                return;
            }
            *flow_in_counts.entry(edge.to.node.as_str()).or_insert(0) += 1;
            *flow_out_counts
                .entry((edge.from.node.as_str(), edge.from.port.as_str()))
                .or_insert(0) += 1;
        }
        EdgeKind::Data => {
            if !from_port.port_type.is_data() || !to_port.port_type.is_data() {
                ctx.error(
                    "EDGE_KIND_MISMATCH",
                    format!(
                        "data edge `{}` connects flow port ({:?} -> {:?})",
                        edge.id, from_port.port_type, to_port.port_type
                    ),
                    Some(block_id),
                    Some(&edge.from.node),
                    Some(&edge.id),
                );
                return;
            }
            if !PortType::is_compatible(from_port.port_type, to_port.port_type) {
                ctx.error(
                    "TYPE_MISMATCH",
                    format!(
                        "data edge `{}` incompatible types: {:?} -> {:?}",
                        edge.id, from_port.port_type, to_port.port_type
                    ),
                    Some(block_id),
                    Some(&edge.to.node),
                    Some(&edge.id),
                );
                return;
            }
            if let Some((code, msg)) = check_object_type_compatibility(
                from_port.object_type.as_deref(),
                from_port.port_type,
                to_port.object_type.as_deref(),
                to_port.port_type,
            ) {
                ctx.error(
                    code,
                    format!("data edge `{}` {msg}", edge.id),
                    Some(block_id),
                    Some(&edge.to.node),
                    Some(&edge.id),
                );
            }
            *data_in_counts
                .entry((edge.to.node.as_str(), edge.to.port.as_str()))
                .or_insert(0) += 1;
        }
    }
}

fn detect_cycles(
    graph: &BlockGraph,
    kind: EdgeKind,
    block_id: &str,
    ctx: &mut ValidationCtx<'_>,
) {
    let active_nodes: HashSet<&str> = graph
        .nodes
        .iter()
        .filter(|n| !n.is_auxiliary())
        .map(|n| n.id.as_str())
        .collect();

    if active_nodes.is_empty() {
        return;
    }

    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut rev_adj: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut in_deg: HashMap<&str, usize> = active_nodes.iter().map(|&id| (id, 0)).collect();
    let mut out_deg: HashMap<&str, usize> = active_nodes.iter().map(|&id| (id, 0)).collect();
    let mut seen_pairs: HashSet<(&str, &str)> = HashSet::new();

    for edge in &graph.edges {
        if edge.kind != kind {
            continue;
        }
        let from = edge.from.node.as_str();
        let to = edge.to.node.as_str();
        if !active_nodes.contains(from)
            || !active_nodes.contains(to)
            || from == to
            || !seen_pairs.insert((from, to))
        {
            continue;
        }
        adj.entry(from).or_default().push(to);
        rev_adj.entry(to).or_default().push(from);
        if let Some(d) = in_deg.get_mut(to) {
            *d += 1;
        }
        if let Some(d) = out_deg.get_mut(from) {
            *d += 1;
        }
    }

    if kind == EdgeKind::Data {
        for node in &graph.nodes {
            if !active_nodes.contains(node.id.as_str()) {
                continue;
            }
            let mut ref_sources = Vec::new();
            for val in node.params.values() {
                collect_param_ref_nodes(val, &mut ref_sources);
            }
            let to = node.id.as_str();
            for from in ref_sources {
                if !active_nodes.contains(from) || from == to || !seen_pairs.insert((from, to)) {
                    continue;
                }
                adj.entry(from).or_default().push(to);
                rev_adj.entry(to).or_default().push(from);
                if let Some(d) = in_deg.get_mut(to) {
                    *d += 1;
                }
                if let Some(d) = out_deg.get_mut(from) {
                    *d += 1;
                }
            }
        }
    }

    // 双向 Kahn 剥离：先剥离无前驱节点，再剥离无后继节点，仅保留真正处于环中的节点
    let mut alive: HashSet<&str> = active_nodes;
    let mut q_in: VecDeque<&str> = in_deg
        .iter()
        .filter(|&(_, &deg)| deg == 0)
        .map(|(&id, _)| id)
        .collect();

    while let Some(u) = q_in.pop_front() {
        if !alive.remove(u) {
            continue;
        }
        if let Some(neighbors) = adj.get(u) {
            for &v in neighbors {
                if let Some(deg) = in_deg.get_mut(v)
                    && *deg > 0
                {
                    *deg -= 1;
                    if *deg == 0 {
                        q_in.push_back(v);
                    }
                }
            }
        }
    }

    if alive.is_empty() {
        return;
    }

    let mut q_out: VecDeque<&str> = alive
        .iter()
        .filter(|&&id| out_deg.get(id).copied().unwrap_or(0) == 0)
        .copied()
        .collect();

    while let Some(v) = q_out.pop_front() {
        if !alive.remove(v) {
            continue;
        }
        if let Some(preds) = rev_adj.get(v) {
            for &u in preds {
                if alive.contains(u)
                    && let Some(deg) = out_deg.get_mut(u)
                    && *deg > 0
                {
                    *deg -= 1;
                    if *deg == 0 {
                        q_out.push_back(u);
                    }
                }
            }
        }
    }

    if alive.is_empty() {
        return;
    }

    let mut cycle_nodes: Vec<&str> = alive.into_iter().collect();
    cycle_nodes.sort_unstable();
    let kind_label = match kind {
        EdgeKind::Flow => "flow",
        EdgeKind::Data => "data",
    };
    for node_id in cycle_nodes {
        ctx.error(
            "CYCLE_DETECTED",
            format!("{kind_label} cycle detected involving node `{node_id}` in block `{block_id}`"),
            Some(block_id),
            Some(node_id),
            None,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::catalog::ApiDefaultValue;
    use crate::graph::v3::module::{FunctionBlock, PhaseBlock, SharedVarDecl};
    use crate::graph::v3::node::{AssignOp, CosplayCheckMode, SpawnListenerKind, StateQueryKind};
    use crate::graph::v3::value::Vec2;

    fn sample_module() -> MissionModule {
        let mut init = BlockGraph::new();
        let _ = init.add_node(Node::new(
            "n_log",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        ));

        let mut cp1_body = BlockGraph::new();
        let mut n_set = Node::new(
            "n_set",
            NodeKind::SetVar {
                target: "counter".to_string(),
                op: AssignOp::AddAssign,
            },
        );
        n_set
            .params
            .insert("value".to_string(), ParamValue::number(1.0));
        let mut n_goto = Node::new(
            "n_goto",
            NodeKind::Goto {
                thread_expr: None,
                target_label: Some("cp2".to_string()),
            },
        );
        n_goto.position = Vec2::new(200.0, 0.0);
        let _ = cp1_body.add_node(n_set);
        let _ = cp1_body.add_node(n_goto);
        let _ = cp1_body.add_edge(Edge::flow("e1", "n_set", "out_flow", "n_goto", "in_flow"));

        let mut cp2_body = BlockGraph::new();
        let _ = cp2_body.add_node(Node::new("n_ret", NodeKind::Return { has_value: false }));

        MissionModule {
            id: "mod_main".to_string(),
            name: "main".to_string(),
            init,
            flows: vec![MissionFlow {
                id: "flow_main".to_string(),
                name: "main_flow".to_string(),
                var_name: "main_thread".to_string(),
                auto_start: true,
                shared_vars: vec![SharedVarDecl {
                    name: "counter".to_string(),
                    init: ParamValue::number(0.0),
                }],
                init_body: BlockGraph::new(),
                local_listeners: vec![],
                phases: vec![
                    PhaseBlock {
                        id: "phase_cp1".to_string(),
                        name: "cp1".to_string(),
                        params: vec![],
                        body: cp1_body,
                        local_listeners: vec![],
                    local_functions: vec![],
                    },
                    PhaseBlock {
                        id: "phase_cp2".to_string(),
                        name: "cp2".to_string(),
                        params: vec![],
                        body: cp2_body,
                        local_listeners: vec![],
                    local_functions: vec![],
                    },
                ],
            }],
            functions: vec![FunctionBlock {
                id: "fn_helper".to_string(),
                name: "helper_fn".to_string(),
                params: vec!["x".to_string()],
                body: BlockGraph::new(),
            }],
            listeners: vec![],
        }
    }

    #[test]
    fn test_mission_module_and_tagged_param_value_json_roundtrip() {
        let module = sample_module();
        let Ok(json) = serde_json::to_string_pretty(&module) else {
            panic!("failed to serialize MissionModule");
        };
        let Ok(decoded) = serde_json::from_str::<MissionModule>(&json) else {
            panic!("failed to deserialize MissionModule");
        };
        assert_eq!(module, decoded);

        let values = vec![
            ParamValue::Null,
            ParamValue::ref_port("n1", "out_value"),
            ParamValue::expr("_state.DayTime && !_state.Crouching"),
            ParamValue::Literal(ApiDefaultValue::Vec3([1.0, 2.0, 3.0])),
            ParamValue::List(vec![ParamValue::number(1.0), ParamValue::string("a")]),
            ParamValue::Map(vec![("stage".to_string(), ParamValue::string("Residence"))]),
        ];
        let Ok(val_json) = serde_json::to_string(&values) else {
            panic!("failed to serialize ParamValue list");
        };
        assert!(val_json.contains("\"kind\":\"Ref\""));
        assert!(val_json.contains("\"kind\":\"Expr\""));
        assert!(val_json.contains("\"kind\":\"Literal\""));
        assert!(val_json.contains("\"kind\":\"List\""));
        assert!(val_json.contains("\"kind\":\"Map\""));

        let Ok(decoded_vals) = serde_json::from_str::<Vec<ParamValue>>(&val_json) else {
            panic!("failed to deserialize ParamValue list");
        };
        assert_eq!(values, decoded_vals);
    }

    #[test]
    fn test_is_valid_code_ident_and_reserved_words() {
        assert!(is_valid_code_ident("main"));
        assert!(is_valid_code_ident("_state_1"));
        assert!(is_valid_code_ident("cp1b"));

        assert!(!is_valid_code_ident(""));
        assert!(!is_valid_code_ident("1abc"));
        assert!(!is_valid_code_ident("a-b"));
        assert!(!is_valid_code_ident("a.b"));
        for kw in CODE_RESERVED_WORDS {
            assert!(!is_valid_code_ident(kw), "keyword `{kw}` must be rejected");
        }
    }

    #[test]
    fn test_entry_node_id_supports_single_return_break_goto_and_ignores_auxiliary() {
        let catalog = ApiCatalog::global();

        for (id, kind) in [
            ("n_ret", NodeKind::Return { has_value: false }),
            ("n_brk", NodeKind::Break),
            (
                "n_goto",
                NodeKind::Goto {
                    thread_expr: None,
                    target_label: Some("cp2".to_string()),
                },
            ),
        ] {
            let mut g = BlockGraph::new();
            let mut aux = Node::new(
                "c1",
                NodeKind::Comment {
                    text: "note".to_string(),
                },
            );
            aux.position = Vec2::new(-100.0, -100.0);
            let mut target = Node::new(id, kind);
            target.position = Vec2::new(10.0, 20.0);
            let _ = g.add_node(aux);
            let _ = g.add_node(target);
            assert_eq!(g.entry_node_id(catalog), Some(id));
        }

        // 纯辅助节点或纯数据节点无入口
        let mut aux_only = BlockGraph::new();
        let _ = aux_only.add_node(Node::new(
            "g1",
            NodeKind::Group {
                title: "grp".to_string(),
                size: Vec2::new(100.0, 100.0),
            },
        ));
        let _ = aux_only.add_node(Node::new(
            "q1",
            NodeKind::StateQuery {
                query: StateQueryKind::CheckCosplay {
                    cosplay_id: "Maid".to_string(),
                    mode: CosplayCheckMode::Wearing,
                },
            },
        ));
        assert_eq!(aux_only.entry_node_id(catalog), None);

        // 多入口按最左上 (y, x, id) 排序
        let mut multi = BlockGraph::new();
        let mut n_bottom = Node::new("n_b", NodeKind::Break);
        n_bottom.position = Vec2::new(0.0, 50.0);
        let mut n_top_right = Node::new("n_tr", NodeKind::Break);
        n_top_right.position = Vec2::new(100.0, 10.0);
        let mut n_top_left = Node::new("n_tl", NodeKind::Break);
        n_top_left.position = Vec2::new(20.0, 10.0);
        let _ = multi.add_node(n_bottom);
        let _ = multi.add_node(n_top_right);
        let _ = multi.add_node(n_top_left);
        assert_eq!(multi.entry_node_id(catalog), Some("n_tl"));
    }

    #[test]
    fn test_lexical_scope_uniqueness_allows_same_phase_names_across_flows() {
        let catalog = ApiCatalog::global();
        let mut module = sample_module();
        module.flows.push(MissionFlow {
            id: "flow_second".to_string(),
            name: "second_flow".to_string(),
            var_name: "second_thread".to_string(),
            auto_start: true,
            shared_vars: vec![],
            init_body: BlockGraph::new(),
            local_listeners: vec![],
            phases: vec![PhaseBlock {
                id: "phase_second_cp1".to_string(),
                name: "cp1".to_string(), // 与 flow_main 的 cp1 同名，合法
                params: vec![],
                body: BlockGraph::new(),
                local_listeners: vec![],
                    local_functions: vec![],
            }],
        });

        let report = GraphValidator::validate_module(&module, catalog);
        assert!(report.is_ok(), "unexpected errors: {:?}", report.errors());

        // 同一个 MissionFlow 内部阶段重名必须报错
        module.flows[0].phases.push(PhaseBlock {
            id: "phase_dup".to_string(),
            name: "cp1".to_string(),
            params: vec![],
            body: BlockGraph::new(),
            local_listeners: vec![],
                    local_functions: vec![],
        });
        let dup_report = GraphValidator::validate_module(&module, catalog);
        assert!(!dup_report.is_ok());
        assert!(
            dup_report
                .errors()
                .iter()
                .any(|i| i.code == "DUPLICATE_FLOW_LABEL")
        );
    }

    #[test]
    fn test_flow_and_data_cycle_detection_and_valid_report() {
        let catalog = ApiCatalog::global();
        let mut module = sample_module();

        // 构造 Flow 环: n1 -> n2 -> n1
        let mut body = BlockGraph::new();
        let _ = body.add_node(Node::new(
            "n1",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        ));
        let _ = body.add_node(Node::new(
            "n2",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        ));
        let _ = body.add_edge(Edge::flow("ef1", "n1", "out_flow", "n2", "in_flow"));
        let _ = body.add_edge(Edge::flow("ef2", "n2", "out_flow", "n1", "in_flow"));

        module.flows[0].phases[1].body = body;
        let report = GraphValidator::validate_module(&module, catalog);
        assert!(!report.is_ok());
        assert!(report.errors().iter().any(|i| i.code == "CYCLE_DETECTED"));
        assert!(report.errors().iter().any(|i| i.code == "NO_ENTRY_NODE"));

        // 构造 Data 环: d1 <-> d2
        let mut data_body = BlockGraph::new();
        let _ = data_body.add_node(Node::new(
            "d1",
            NodeKind::ApiCall {
                api_id: "vector3_add".to_string(),
            },
        ));
        let _ = data_body.add_node(Node::new(
            "d2",
            NodeKind::ApiCall {
                api_id: "vector3_add".to_string(),
            },
        ));
        let _ = data_body.add_edge(Edge::data("ed1", "d1", "out_vector", "d2", "vector1"));
        let _ = data_body.add_edge(Edge::data("ed2", "d2", "out_vector", "d1", "vector1"));
        module.flows[0].phases[1].body = data_body;
        let data_report = GraphValidator::validate_module(&module, catalog);
        assert!(!data_report.is_ok());
        assert!(
            data_report
                .errors()
                .iter()
                .any(|i| i.code == "CYCLE_DETECTED"
                    && (i.node_id.as_deref() == Some("d1")
                        || i.node_id.as_deref() == Some("d2")))
        );
    }

    #[test]
    fn test_event_listener_requires_non_empty_event_name() {
        let catalog = ApiCatalog::global();
        let mut module = sample_module();
        module.listeners.push(ListenerBlock {
            id: "lst_evt".to_string(),
            name: "on_evt".to_string(),
            kind: SpawnListenerKind::EventListenerLocal,
            event_name: Some("   ".to_string()),
            auto_spawn: false,
            var_name: None,
            params: vec![],
            body: BlockGraph::new(),
        });

        let mut body = BlockGraph::new();
        let _ = body.add_node(Node::new(
            "sp_evt",
            NodeKind::SpawnListener {
                listener_kind: SpawnListenerKind::EventListener,
                target_label: Some("helper_fn".to_string()),
                event_name: None,
            },
        ));
        module.init = body;

        let report = GraphValidator::validate_module(&module, catalog);
        let missing_evt_count = report
            .errors()
            .iter()
            .filter(|i| i.code == "MISSING_EVENT_NAME")
            .count();
        assert_eq!(missing_evt_count, 2);
    }

    #[test]
    fn test_port_type_compatibility_and_mismatch_rejection() {
        let catalog = ApiCatalog::global();
        let mut module = sample_module();

        // 合法：GetRandomPosition (List) -> SetPlayerPosition (Vector)
        let mut ok_body = BlockGraph::new();
        let mut n_rand = Node::new(
            "n_rand",
            NodeKind::ApiCall {
                api_id: "get_random_position".to_string(),
            },
        );
        n_rand
            .params
            .insert("min_range".to_string(), ParamValue::number(1.0));
        let _ = ok_body.add_node(n_rand);
        let _ = ok_body.add_node(Node::new(
            "n_pos",
            NodeKind::ApiCall {
                api_id: "set_player_position_list".to_string(),
            },
        ));
        let _ = ok_body.add_edge(Edge::data(
            "e_ok",
            "n_rand",
            "out_position",
            "n_pos",
            "position",
        ));
        module.init = ok_body;
        let ok_report = GraphValidator::validate_module(&module, catalog);
        assert!(ok_report.is_ok(), "unexpected errors: {:?}", ok_report.errors());

        // 非法：GetLanguage (String) -> SetPlayerPosition (Vector)
        let mut bad_body = BlockGraph::new();
        let _ = bad_body.add_node(Node::new(
            "n_lang",
            NodeKind::ApiCall {
                api_id: "get_language".to_string(),
            },
        ));
        let _ = bad_body.add_node(Node::new(
            "n_pos",
            NodeKind::ApiCall {
                api_id: "set_player_position_list".to_string(),
            },
        ));
        let _ = bad_body.add_edge(Edge::data(
            "e_bad",
            "n_lang",
            "out_language",
            "n_pos",
            "position",
        ));
        module.init = bad_body;
        let bad_report = GraphValidator::validate_module(&module, catalog);
        assert!(!bad_report.is_ok());
        assert!(bad_report.errors().iter().any(|i| i.code == "TYPE_MISMATCH"));
    }

    #[test]
    fn test_project_symbol_table_cross_file_calls_and_conflicts() {
        let catalog = ApiCatalog::global();

        let mut mod_a = sample_module();
        let mut init_a = BlockGraph::new();
        let mut sp_common = Node::new(
            "sp_common",
            NodeKind::SpawnListener {
                listener_kind: SpawnListenerKind::Listener,
                target_label: Some("common_tick".to_string()),
                event_name: None,
            },
        );
        sp_common.result_var = Some("common_lst".to_string());
        let _ = init_a.add_node(sp_common);
        mod_a.init = init_a;

        let mut mod_b = MissionModule {
            id: "mod_common".to_string(),
            name: "common".to_string(),
            init: BlockGraph::new(),
            flows: vec![],
            functions: vec![],
            listeners: vec![ListenerBlock {
                id: "lst_common".to_string(),
                name: "common_tick".to_string(),
                kind: SpawnListenerKind::Listener,
                event_name: None,
                auto_spawn: false,
                var_name: None,
                params: vec![],
                body: BlockGraph::new(),
            }],
        };

        // 跨文件引用 common_tick 合法
        let ok_report = GraphValidator::validate_project(&[&mod_a, &mod_b], catalog);
        assert!(ok_report.is_ok(), "unexpected errors: {:?}", ok_report.errors());

        // 跨文件顶层重名冲突必须报错
        mod_b.functions.push(FunctionBlock {
            id: "fn_dup".to_string(),
            name: "helper_fn".to_string(),
            params: vec![],
            body: BlockGraph::new(),
        });
        let dup_report = GraphValidator::validate_project(&[&mod_a, &mod_b], catalog);
        assert!(!dup_report.is_ok());
        assert!(
            dup_report
                .errors()
                .iter()
                .any(|i| i.code == "DUPLICATE_TOP_LEVEL_LABEL")
        );
    }

    #[test]
    fn test_method_call_destroy_forbidden_and_thread_sublabel_allowed() {
        let catalog = ApiCatalog::global();
        let mut module = sample_module();
        let mut body = BlockGraph::new();
        let _ = body.add_node(Node::new(
            "m_destroy",
            NodeKind::MethodCall {
                object_type: Some("Area".to_string()),
                method: "Destroy".to_string(),
            },
        ));
        let _ = body.add_node(Node::new(
            "m_sub",
            NodeKind::MethodCall {
                object_type: Some("Thread".to_string()),
                method: "CustomSubLabel".to_string(),
            },
        ));
        let _ = body.add_node(Node::new(
            "api_missing",
            NodeKind::ApiCall {
                api_id: "nonexistent_api".to_string(),
            },
        ));
        module.init = body;

        let report = GraphValidator::validate_module(&module, catalog);
        assert!(
            report
                .errors()
                .iter()
                .any(|i| i.code == "FORBIDDEN_METHOD_DESTROY")
        );
        assert!(
            report
                .errors()
                .iter()
                .any(|i| i.code == "UNKNOWN_API_ID")
        );
        // Thread.CustomSubLabel 不应报 UNKNOWN_OBJECT_METHOD
        assert!(
            !report
                .errors()
                .iter()
                .any(|i| i.code == "UNKNOWN_OBJECT_METHOD")
        );
    }

    #[test]
    fn test_p0_1_nested_ref_in_map_and_list_is_allowed_and_type_checked() {
        let catalog = ApiCatalog::global();
        let mut module = sample_module();

        // P0-1 攻击样例: CreateSnapshot -> Goto(params: { sso: Ref(n_snap, out_snapshot) })
        let mut body = BlockGraph::new();
        let mut n_snap = Node::new(
            "n_snap",
            NodeKind::ApiCall {
                api_id: "create_snapshot".to_string(),
            },
        );
        n_snap.params.insert(
            "position".to_string(),
            ParamValue::Literal(ApiDefaultValue::Vec3([0.0, 1.0, 0.0])),
        );
        n_snap.params.insert(
            "direction".to_string(),
            ParamValue::Literal(ApiDefaultValue::Vec3([0.0, 0.0, 1.0])),
        );
        n_snap.result_var = Some("snap".to_string());

        let mut n_goto = Node::new(
            "n_goto",
            NodeKind::Goto {
                thread_expr: None,
                target_label: Some("cp2".to_string()),
            },
        );
        n_goto.params.insert(
            "params".to_string(),
            ParamValue::Map(vec![(
                "sso".to_string(),
                ParamValue::ref_port("n_snap", "out_snapshot"),
            )]),
        );
        let _ = body.add_node(n_snap);
        let _ = body.add_node(n_goto);
        let _ = body.add_edge(Edge::flow("ef1", "n_snap", "out_flow", "n_goto", "in_flow"));

        module.flows[0].phases[0].body = body;
        let report = GraphValidator::validate_module(&module, catalog);
        assert!(report.is_ok(), "unexpected errors: {:?}", report.errors());

        // VariadicPositional element-level mismatch must still be caught inside List
        let mut bad_body = BlockGraph::new();
        let n_rand = Node::new(
            "n_rand",
            NodeKind::ApiCall {
                api_id: "get_random_position".to_string(),
            },
        );
        let mut n_zone = Node::new(
            "n_zone",
            NodeKind::ApiCall {
                api_id: "create_zone".to_string(),
            },
        );
        n_zone.params.insert(
            "areas".to_string(),
            ParamValue::List(vec![ParamValue::ref_port("n_rand", "out_position")]),
        );
        let _ = bad_body.add_node(n_rand);
        let _ = bad_body.add_node(n_zone);
        module.init = bad_body;
        let bad_report = GraphValidator::validate_module(&module, catalog);
        assert!(bad_report.errors().iter().any(|i| i.code == "TYPE_MISMATCH"));
    }

    #[test]
    fn test_p0_2_and_p1_5_reserved_thread_handle_and_cross_file_symbol_collision() {
        let catalog = ApiCatalog::global();
        let mut module = sample_module();
        module.flows[0].shared_vars.push(SharedVarDecl {
            name: "thread".to_string(),
            init: ParamValue::number(1.0),
        });
        module.flows[0].local_listeners.push(ListenerBlock {
            id: "lst_collide".to_string(),
            name: "tick_collide".to_string(),
            kind: SpawnListenerKind::Listener,
            event_name: None,
            auto_spawn: true,
            var_name: Some("counter".to_string()),
            params: vec![],
            body: BlockGraph::new(),
        });
        module.flows.push(MissionFlow {
            id: "flow_dup_handle".to_string(),
            name: "second_flow".to_string(),
            var_name: "main_thread".to_string(), // 与 flow_main 碰撞
            auto_start: true,
            shared_vars: vec![],
            init_body: BlockGraph::new(),
            local_listeners: vec![],
            phases: vec![],
        });

        let report = GraphValidator::validate_module(&module, catalog);
        assert!(
            report
                .errors()
                .iter()
                .any(|i| i.code == "RESERVED_SHARED_VAR")
        );
        assert!(
            report
                .errors()
                .iter()
                .filter(|i| i.code == "DUPLICATE_HANDLE_VAR")
                .count()
                >= 2
        );

        // validate_module_with_symbols 跨模块重名校验
        let mod_a = sample_module();
        let mut mod_b = sample_module();
        mod_b.id = "mod_other".to_string();
        mod_b.name = "other".to_string();
        let (symbols, _) = ProjectSymbolTable::from_modules(&[&mod_a]);
        let sym_report = GraphValidator::validate_module_with_symbols(&mod_b, catalog, &symbols);
        assert!(
            sym_report
                .errors()
                .iter()
                .any(|i| i.code == "DUPLICATE_TOP_LEVEL_LABEL")
        );
    }

    #[test]
    fn test_p0_3_dangling_listener_rejected_and_consumed_listener_allowed() {
        let catalog = ApiCatalog::global();
        let mut module = sample_module();
        module.listeners.push(ListenerBlock {
            id: "lst_dangling".to_string(),
            name: "dangling_lst".to_string(),
            kind: SpawnListenerKind::Listener,
            event_name: None,
            auto_spawn: true,
            var_name: None,
            params: vec![],
            body: BlockGraph::new(),
        });

        let mut init_bad = BlockGraph::new();
        let _ = init_bad.add_node(Node::new(
            "sp_bad",
            NodeKind::SpawnListener {
                listener_kind: SpawnListenerKind::Listener,
                target_label: Some("helper_fn".to_string()),
                event_name: None,
            },
        ));
        module.init = init_bad;

        let report = GraphValidator::validate_module(&module, catalog);
        assert_eq!(
            report
                .errors()
                .iter()
                .filter(|i| i.code == "DANGLING_LISTENER")
                .count(),
            2
        );

        // 通过 Data 边消费 out_listener 则合法
        let mut mod_ok = sample_module();
        let mut init_ok = BlockGraph::new();
        let sp_ok = Node::new(
            "sp_ok",
            NodeKind::SpawnListener {
                listener_kind: SpawnListenerKind::Listener,
                target_label: Some("helper_fn".to_string()),
                event_name: None,
            },
        );
        let n_set = Node::new(
            "n_hold",
            NodeKind::SetVar {
                target: "holder".to_string(),
                op: AssignOp::Assign,
            },
        );
        let _ = init_ok.add_node(sp_ok);
        let _ = init_ok.add_node(n_set);
        let _ = init_ok.add_edge(Edge::flow("ef", "sp_ok", "out_flow", "n_hold", "in_flow"));
        let _ = init_ok.add_edge(Edge::data("ed", "sp_ok", "out_listener", "n_hold", "value"));
        mod_ok.init = init_ok;
        let ok_report = GraphValidator::validate_module(&mod_ok, catalog);
        assert!(ok_report.is_ok(), "unexpected errors: {:?}", ok_report.errors());
    }

    #[test]
    fn test_p0_4_structured_flow_merge_multiple_entries_and_unreachable_nodes() {
        let catalog = ApiCatalog::global();

        // 1. 分支汇合 flow_in > 1
        let mut mod_merge = sample_module();
        let mut g_merge = BlockGraph::new();
        let mut n_if = Node::new("n_if", NodeKind::If { elseif_count: 0 });
        n_if.params.insert("cond".to_string(), ParamValue::bool(true));
        let n_a = Node::new(
            "n_a",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        let n_b = Node::new(
            "n_b",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        let n_m = Node::new(
            "n_m",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        for n in [n_if, n_a, n_b, n_m] {
            let _ = g_merge.add_node(n);
        }
        let _ = g_merge.add_edge(Edge::flow("e1", "n_if", "out_true", "n_a", "in_flow"));
        let _ = g_merge.add_edge(Edge::flow("e2", "n_if", "out_false", "n_b", "in_flow"));
        let _ = g_merge.add_edge(Edge::flow("e3", "n_a", "out_flow", "n_m", "in_flow"));
        let _ = g_merge.add_edge(Edge::flow("e4", "n_b", "out_flow", "n_m", "in_flow"));
        mod_merge.init = g_merge;
        let merge_report = GraphValidator::validate_module(&mod_merge, catalog);
        assert!(
            merge_report
                .errors()
                .iter()
                .any(|i| i.code == "MULTIPLE_FLOW_INPUTS")
        );

        // 2. 多个断连入口节点
        let mut mod_multi = sample_module();
        let mut g_multi = BlockGraph::new();
        let _ = g_multi.add_node(Node::new(
            "n1",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        ));
        let _ = g_multi.add_node(Node::new(
            "n2",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        ));
        mod_multi.init = g_multi;
        let multi_report = GraphValidator::validate_module(&mod_multi, catalog);
        assert!(
            multi_report
                .errors()
                .iter()
                .any(|i| i.code == "MULTIPLE_ENTRY_NODES")
        );

        // 3. 孤立不可达 Flow 环 (单入口 + 断连小环)
        let mut mod_unreach = sample_module();
        let mut g_unreach = BlockGraph::new();
        let _ = g_unreach.add_node(Node::new(
            "entry",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        ));
        let _ = g_unreach.add_node(Node::new(
            "c1",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        ));
        let _ = g_unreach.add_node(Node::new(
            "c2",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        ));
        let _ = g_unreach.add_edge(Edge::flow("ec1", "c1", "out_flow", "c2", "in_flow"));
        let _ = g_unreach.add_edge(Edge::flow("ec2", "c2", "out_flow", "c1", "in_flow"));
        mod_unreach.init = g_unreach;
        let unreach_report = GraphValidator::validate_module(&mod_unreach, catalog);
        assert!(
            unreach_report
                .errors()
                .iter()
                .any(|i| i.code == "UNREACHABLE_FLOW_NODE")
        );
    }

    #[test]
    fn test_p0_5_map_keys_method_in_api_call_and_required_params() {
        let catalog = ApiCatalog::global();

        // PortSpec.required 正确透传
        let create_area_node = Node::new(
            "na",
            NodeKind::ApiCall {
                api_id: "create_area_sphere".to_string(),
            },
        );
        let stage_port = create_area_node.find_input_port(catalog, "stage");
        assert!(stage_port.is_some_and(|p| p.required));

        let mut module = sample_module();
        let mut body = BlockGraph::new();

        // 1. CreateList 非法与重复 Map 键名
        let mut n_list = Node::new(
            "n_list",
            NodeKind::ApiCall {
                api_id: "create_list".to_string(),
            },
        );
        n_list.params.insert(
            "named_items".to_string(),
            ParamValue::Map(vec![
                ("bad key!".to_string(), ParamValue::number(1.0)),
                ("if".to_string(), ParamValue::number(2.0)),
                ("ok_key".to_string(), ParamValue::number(3.0)),
                ("ok_key".to_string(), ParamValue::number(4.0)),
            ]),
        );

        // 2. ApiCall 误用 Method 条目 ID
        let n_method_as_api = Node::new(
            "n_bad_api",
            NodeKind::ApiCall {
                api_id: "mission_panel_set_visible".to_string(),
            },
        );

        // 3. CreateArea 缺少必填参数
        let n_area_missing = Node::new(
            "n_area",
            NodeKind::ApiCall {
                api_id: "create_area_sphere".to_string(),
            },
        );

        for n in [n_list, n_method_as_api, n_area_missing] {
            let _ = body.add_node(n);
        }
        module.init = body;

        let report = GraphValidator::validate_module(&module, catalog);
        assert_eq!(
            report
                .errors()
                .iter()
                .filter(|i| i.code == "INVALID_IDENTIFIER")
                .count(),
            2
        );
        assert!(
            report
                .errors()
                .iter()
                .any(|i| i.code == "DUPLICATE_MAP_KEY")
        );
        assert!(
            report
                .errors()
                .iter()
                .any(|i| i.code == "METHOD_IN_API_CALL")
        );
        assert!(
            report
                .errors()
                .iter()
                .any(|i| i.code == "MISSING_REQUIRED_PARAM")
        );
    }

    #[test]
    fn test_p1_1_and_p1_2_no_ghost_params_port_and_dynamic_or_cross_thread_goto() {
        let catalog = ApiCatalog::global();

        // P1-1: 不应暴露 params 幽灵端口
        let sp = Node::new(
            "sp",
            NodeKind::SpawnListener {
                listener_kind: SpawnListenerKind::LocalListener,
                target_label: Some("helper_fn".to_string()),
                event_name: None,
            },
        );
        assert!(sp.find_input_port(catalog, "params").is_none());

        let mut mod_ghost = sample_module();
        let mut g_ghost = BlockGraph::new();
        let n_lst = Node::new(
            "n_l",
            NodeKind::ApiCall {
                api_id: "create_list".to_string(),
            },
        );
        let mut sp2 = sp.clone();
        sp2.id = "sp2".to_string();
        sp2.result_var = Some("lst".to_string());
        let _ = g_ghost.add_node(n_lst);
        let _ = g_ghost.add_node(sp2);
        let _ = g_ghost.add_edge(Edge::data("ed", "n_l", "out_list", "sp2", "params"));
        mod_ghost.init = g_ghost;
        let ghost_report = GraphValidator::validate_module(&mod_ghost, catalog);
        assert!(ghost_report.errors().iter().any(|i| i.code == "MISSING_PORT"));

        // P1-2: 动态 Goto label 与带 thread Data 边的跨线程 Goto
        let mut mod_ok = sample_module();
        let mut g_ok = BlockGraph::new();
        let mut n_th = Node::new(
            "n_th",
            NodeKind::SpawnThread {
                target_label: Some("helper_fn".to_string()),
            },
        );
        n_th.result_var = Some("sub".to_string());
        let n_goto_remote = Node::new(
            "n_gr",
            NodeKind::Goto {
                thread_expr: None,
                target_label: Some("sub_private_phase".to_string()),
            },
        );
        let mut n_goto_dyn = Node::new(
            "n_gd",
            NodeKind::Goto {
                thread_expr: None,
                target_label: None,
            },
        );
        n_goto_dyn
            .params
            .insert("label".to_string(), ParamValue::expr("nextcheckpoint"));
        for n in [n_th, n_goto_remote, n_goto_dyn] {
            let _ = g_ok.add_node(n);
        }
        let _ = g_ok.add_edge(Edge::flow("ef1", "n_th", "out_flow", "n_gr", "in_flow"));
        let _ = g_ok.add_edge(Edge::data("ed_th", "n_th", "out_thread", "n_gr", "thread"));
        let _ = g_ok.add_edge(Edge::flow("ef2", "n_gr", "out_flow", "n_gd", "in_flow"));
        mod_ok.init = g_ok;

        let ok_report = GraphValidator::validate_module(&mod_ok, catalog);
        assert!(ok_report.is_ok(), "unexpected errors: {:?}", ok_report.errors());
    }

    #[test]
    fn test_p1_3_ref_cycle_object_mismatch_shared_var_ref_and_cross_branch_order() {
        let catalog = ApiCatalog::global();

        // 1. ParamValue::Ref 环逃逸 + SharedVarDecl::init 含 Ref
        let mut mod_cycle = sample_module();
        mod_cycle.flows[0].shared_vars.push(SharedVarDecl {
            name: "bad_shared".to_string(),
            init: ParamValue::ref_port("n1", "out_value"),
        });
        let mut g_cycle = BlockGraph::new();
        let mut a = Node::new(
            "a",
            NodeKind::ApiCall {
                api_id: "sin".to_string(),
            },
        );
        a.params
            .insert("angle".to_string(), ParamValue::ref_port("b", "out_value"));
        let mut b = Node::new(
            "b",
            NodeKind::ApiCall {
                api_id: "sin".to_string(),
            },
        );
        b.params
            .insert("angle".to_string(), ParamValue::ref_port("a", "out_value"));
        let _ = g_cycle.add_node(a);
        let _ = g_cycle.add_node(b);
        mod_cycle.init = g_cycle;

        let rep_cycle = GraphValidator::validate_module(&mod_cycle, catalog);
        assert!(rep_cycle.errors().iter().any(|i| i.code == "CYCLE_DETECTED"));
        assert!(
            rep_cycle
                .errors()
                .iter()
                .any(|i| i.code == "INVALID_SHARED_VAR_REF")
        );

        // 2. ParamValue::Ref object_type mismatch
        let mut mod_obj = sample_module();
        let mut g_obj = BlockGraph::new();
        let mut n_area = Node::new(
            "n_area",
            NodeKind::ApiCall {
                api_id: "create_area_sphere".to_string(),
            },
        );
        n_area.params.insert("type".to_string(), ParamValue::string("sphere"));
        n_area.params.insert("stage".to_string(), ParamValue::string("Residence"));
        n_area.params.insert("x".to_string(), ParamValue::number(0.0));
        n_area.params.insert("y".to_string(), ParamValue::number(0.0));
        n_area.params.insert("z".to_string(), ParamValue::number(0.0));
        n_area.params.insert("r".to_string(), ParamValue::number(1.0));
        let mut n_panel_vis = Node::new(
            "n_pv",
            NodeKind::MethodCall {
                object_type: Some("MissionPanel".to_string()),
                method: "SetVisible".to_string(),
            },
        );
        n_panel_vis
            .params
            .insert("target".to_string(), ParamValue::ref_port("n_area", "out_area"));
        n_panel_vis
            .params
            .insert("visible".to_string(), ParamValue::bool(true));
        let _ = g_obj.add_node(n_area);
        let _ = g_obj.add_node(n_panel_vis);
        let _ = g_obj.add_edge(Edge::flow("ef", "n_area", "out_flow", "n_pv", "in_flow"));
        mod_obj.init = g_obj;
        let rep_obj = GraphValidator::validate_module(&mod_obj, catalog);
        assert!(
            rep_obj
                .errors()
                .iter()
                .any(|i| i.code == "OBJECT_TYPE_MISMATCH")
        );

        // 3. 兄弟分支跨引用 (out_true -> out_false)
        let mut mod_branch = sample_module();
        let mut g_br = BlockGraph::new();
        let mut n_if = Node::new("n_if", NodeKind::If { elseif_count: 0 });
        n_if.params.insert("cond".to_string(), ParamValue::bool(true));
        let mut n_area2 = Node::new(
            "n_area",
            NodeKind::ApiCall {
                api_id: "create_area_sphere".to_string(),
            },
        );
        n_area2.result_var = Some("area".to_string());
        n_area2.params.insert("type".to_string(), ParamValue::string("sphere"));
        n_area2.params.insert("stage".to_string(), ParamValue::string("Residence"));
        n_area2.params.insert("x".to_string(), ParamValue::number(0.0));
        n_area2.params.insert("y".to_string(), ParamValue::number(0.0));
        n_area2.params.insert("z".to_string(), ParamValue::number(0.0));
        n_area2.params.insert("r".to_string(), ParamValue::number(1.0));
        let n_log = Node::new(
            "n_log",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        for n in [n_if, n_area2, n_log] {
            let _ = g_br.add_node(n);
        }
        let _ = g_br.add_edge(Edge::flow("ef1", "n_if", "out_true", "n_area", "in_flow"));
        let _ = g_br.add_edge(Edge::flow("ef2", "n_if", "out_false", "n_log", "in_flow"));
        let _ = g_br.add_edge(Edge::data("ed1", "n_area", "out_area", "n_log", "output"));
        mod_branch.init = g_br;
        let rep_br = GraphValidator::validate_module(&mod_branch, catalog);
        assert!(
            rep_br
                .errors()
                .iter()
                .any(|i| i.code == "INVALID_DATA_FLOW_ORDER")
        );
    }

    #[test]
    fn test_p1_4_and_p2_lvalue_readonly_target_literal_statepath_multiline_and_break() {
        let catalog = ApiCatalog::global();
        let mut module = sample_module();
        let mut body = BlockGraph::new();

        let n_bad_lval1 = Node::new(
            "sv1",
            NodeKind::SetVar {
                target: "list[0".to_string(),
                op: AssignOp::Assign,
            },
        );
        let n_bad_lval2 = Node::new(
            "sv2",
            NodeKind::SetVar {
                target: "a.b = 1; x".to_string(),
                op: AssignOp::Assign,
            },
        );
        let n_ro_state = Node::new(
            "sv3",
            NodeKind::SetVar {
                target: "_state.DayTime".to_string(),
                op: AssignOp::Assign,
            },
        );
        let mut n_method_no_target = Node::new(
            "mc1",
            NodeKind::MethodCall {
                object_type: Some("MissionPanel".to_string()),
                method: "SetVisible".to_string(),
            },
        );
        n_method_no_target
            .params
            .insert("visible".to_string(), ParamValue::bool(true));
        let n_bad_lit = Node::new(
            "lit1",
            NodeKind::LiteralOrExpr {
                value_type: PortType::Flow,
            },
        );
        let n_bad_state_path = Node::new(
            "sq1",
            NodeKind::StateQuery {
                query: StateQueryKind::StatePath {
                    path: ".Position".to_string(),
                },
            },
        );
        let mut n_multi_expr = Node::new(
            "log_m",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        n_multi_expr
            .params
            .insert("output".to_string(), ParamValue::expr("a +\nb"));
        let n_brk = Node::new("brk1", NodeKind::Break);

        // CheckHandcuffs 输出应为 Boolean
        let n_hc = Node::new(
            "hc1",
            NodeKind::StateQuery {
                query: StateQueryKind::CheckHandcuffs { check_type: None },
            },
        );
        assert_eq!(
            n_hc.find_output_port(catalog, "out_value").map(|p| p.port_type),
            Some(PortType::Boolean)
        );

        let chain_ids = ["sv1", "sv2", "sv3", "mc1", "log_m", "brk1"];
        for n in [
            n_bad_lval1,
            n_bad_lval2,
            n_ro_state,
            n_method_no_target,
            n_bad_state_path,
            n_multi_expr,
            n_brk,
        ] {
            let _ = body.add_node(n);
        }
        for (i, pair) in chain_ids.windows(2).enumerate() {
            let _ = body.add_edge(Edge::flow(
                &format!("ef_{i}"),
                pair[0],
                "out_flow",
                pair[1],
                "in_flow",
            ));
        }
        module.init = body;

        let report = GraphValidator::validate_module(&module, catalog);
        assert_eq!(
            report
                .errors()
                .iter()
                .filter(|i| i.code == "INVALID_LVALUE")
                .count(),
            2
        );
        assert!(
            report
                .errors()
                .iter()
                .any(|i| i.code == "READONLY_GLOBAL_WRITE")
        );
        assert!(
            report
                .errors()
                .iter()
                .any(|i| i.code == "MISSING_METHOD_TARGET")
        );
        assert!(
            report
                .errors()
                .iter()
                .any(|i| i.code == "INVALID_STATE_PATH")
        );
        assert!(
            report
                .errors()
                .iter()
                .any(|i| i.code == "MULTILINE_INLINE_EXPR")
        );
        assert!(
            report
                .warnings()
                .iter()
                .any(|i| i.code == "BREAK_OUTSIDE_LOOP")
        );

        let mut mod_lit = sample_module();
        let mut g_lit = BlockGraph::new();
        let _ = g_lit.add_node(n_bad_lit);
        mod_lit.init = g_lit;
        let lit_report = GraphValidator::validate_module(&mod_lit, catalog);
        assert!(
            lit_report
                .errors()
                .iter()
                .any(|i| i.code == "INVALID_LITERAL_TYPE")
        );
    }

    #[test]
    fn test_p1_b_cross_file_top_level_handle_var_collision() {
        let catalog = ApiCatalog::global();

        let mod_a = MissionModule {
            id: "mod_a".to_string(),
            name: "main".to_string(),
            init: BlockGraph::new(),
            flows: vec![MissionFlow {
                id: "flow_a".to_string(),
                name: "quest_a".to_string(),
                var_name: "thread".to_string(),
                auto_start: true,
                shared_vars: vec![],
                init_body: BlockGraph::new(),
                local_listeners: vec![],
                phases: vec![],
            }],
            functions: vec![],
            listeners: vec![ListenerBlock {
                id: "lst_a".to_string(),
                name: "tick_a".to_string(),
                kind: SpawnListenerKind::Listener,
                event_name: None,
                auto_spawn: true,
                var_name: Some("tick".to_string()),
                params: vec![],
                body: BlockGraph::new(),
            }],
        };

        let mod_b = MissionModule {
            id: "mod_b".to_string(),
            name: "side".to_string(),
            init: BlockGraph::new(),
            flows: vec![MissionFlow {
                id: "flow_b".to_string(),
                name: "quest_b".to_string(),
                var_name: "thread".to_string(), // 与 mod_a 跨文件撞名
                auto_start: true,
                shared_vars: vec![],
                init_body: BlockGraph::new(),
                local_listeners: vec![],
                phases: vec![],
            }],
            functions: vec![],
            listeners: vec![ListenerBlock {
                id: "lst_b".to_string(),
                name: "tick_b".to_string(),
                kind: SpawnListenerKind::Listener,
                event_name: None,
                auto_spawn: true,
                var_name: Some("tick".to_string()), // 与 mod_a 跨文件撞名
                params: vec![],
                body: BlockGraph::new(),
            }],
        };

        let proj_report = GraphValidator::validate_project(&[&mod_a, &mod_b], catalog);
        assert_eq!(
            proj_report
                .errors()
                .iter()
                .filter(|i| i.code == "DUPLICATE_HANDLE_VAR")
                .count(),
            2
        );

        let (symbols_a, issues_a) = ProjectSymbolTable::from_modules(&[&mod_a]);
        assert!(issues_a.is_empty());
        assert!(symbols_a.contains_top_level_handle("thread"));
        assert!(symbols_a.contains_top_level_handle("tick"));

        let sym_report = GraphValidator::validate_module_with_symbols(&mod_b, catalog, &symbols_a);
        assert_eq!(
            sym_report
                .errors()
                .iter()
                .filter(|i| i.code == "DUPLICATE_HANDLE_VAR")
                .count(),
            2
        );
    }

    #[test]
    fn test_p2_1_p2_2_p2_3_thread_required_bracket_statepath_and_set_buttons_clear() {
        let catalog = ApiCatalog::global();

        // P2-1: Thread.Goto 官方内置方法漏填 label_name 报错，Thread.CustomSubLabel 放行
        let mut mod_thread = sample_module();
        let mut body_thread = BlockGraph::new();
        let _ = body_thread.add_node(Node::new(
            "m_goto_missing",
            NodeKind::MethodCall {
                object_type: Some("Thread".to_string()),
                method: "Goto".to_string(),
            },
        ));
        let mut n_sub = Node::new(
            "m_custom",
            NodeKind::MethodCall {
                object_type: Some("Thread".to_string()),
                method: "CustomSubLabel".to_string(),
            },
        );
        n_sub.params.insert(
            "params".to_string(),
            ParamValue::Map(vec![("arg".to_string(), ParamValue::number(1.0))]),
        );
        let _ = body_thread.add_node(n_sub);
        let _ = body_thread.add_edge(Edge::flow(
            "ef_t",
            "m_goto_missing",
            "out_flow",
            "m_custom",
            "in_flow",
        ));
        mod_thread.init = body_thread;
        let rep_thread = GraphValidator::validate_module(&mod_thread, catalog);
        assert!(
            rep_thread
                .errors()
                .iter()
                .any(|i| i.code == "MISSING_REQUIRED_PARAM" && i.node_id.as_deref() == Some("m_goto_missing"))
        );
        assert!(
            !rep_thread
                .errors()
                .iter()
                .any(|i| i.node_id.as_deref() == Some("m_custom"))
        );

        // P2-2: 合法下标路径允许，非法段报错；P2-3: 无参 MessengerChat.SetButtons() 合法
        let mut mod_ok = sample_module();
        let mut body_ok = BlockGraph::new();
        for (id, path) in [
            ("sq_npc", "NPCs[0].ID"),
            ("sq_item", "Items[\"Dildo\"]"),
            ("sq_stage", "Position.stage"),
        ] {
            let _ = body_ok.add_node(Node::new(
                id,
                NodeKind::StateQuery {
                    query: StateQueryKind::StatePath {
                        path: path.to_string(),
                    },
                },
            ));
        }
        let mut n_btn_clear = Node::new(
            "mc_clear",
            NodeKind::MethodCall {
                object_type: Some("MessengerChat".to_string()),
                method: "SetButtons".to_string(),
            },
        );
        n_btn_clear
            .params
            .insert("target".to_string(), ParamValue::expr("chat"));
        let _ = body_ok.add_node(n_btn_clear);
        mod_ok.init = body_ok;
        let rep_ok = GraphValidator::validate_module(&mod_ok, catalog);
        assert!(rep_ok.is_ok(), "unexpected errors: {:?}", rep_ok.errors());

        let mut mod_bad_sp = sample_module();
        let mut body_bad_sp = BlockGraph::new();
        for (id, path) in [
            ("sp1", ".Position"),
            ("sp2", "NPCs[]"),
            ("sp3", "NPCs[0"),
        ] {
            let _ = body_bad_sp.add_node(Node::new(
                id,
                NodeKind::StateQuery {
                    query: StateQueryKind::StatePath {
                        path: path.to_string(),
                    },
                },
            ));
        }
        mod_bad_sp.init = body_bad_sp;
        let rep_bad_sp = GraphValidator::validate_module(&mod_bad_sp, catalog);
        assert_eq!(
            rep_bad_sp
                .errors()
                .iter()
                .filter(|i| i.code == "INVALID_STATE_PATH")
                .count(),
            3
        );
    }

    #[test]
    fn test_p1_4_unknown_params_and_set_buttons_overload_guard() {
        let catalog = ApiCatalog::global();

        // 1) MessengerChat.SetButtons 传入拼错参数 `"caption"` 时报 UNKNOWN_PARAM 且 compile 拒绝退回无参 SetButtons()
        let mut mod_typo = sample_module();
        let mut body_typo = BlockGraph::new();
        let mut n_typo = Node::new(
            "mc_typo",
            NodeKind::MethodCall {
                object_type: Some("MessengerChat".to_string()),
                method: "SetButtons".to_string(),
            },
        );
        n_typo
            .params
            .insert("target".to_string(), ParamValue::expr("chat"));
        n_typo
            .params
            .insert("caption".to_string(), ParamValue::string("Click Me"));
        let _ = body_typo.add_node(n_typo);
        mod_typo.init = body_typo;

        let rep_typo = GraphValidator::validate_module(&mod_typo, catalog);
        assert!(
            rep_typo.errors().iter().any(|i| i.code == "UNKNOWN_PARAM"),
            "expected UNKNOWN_PARAM, got: {:?}",
            rep_typo.errors()
        );
        assert!(crate::code_gen::compile_module(&mod_typo, catalog).is_err());

        // 2) ApiCall (`log`) 传未知参数键报 UNKNOWN_PARAM
        let mut mod_api = sample_module();
        let mut body_api = BlockGraph::new();
        let mut n_log = Node::new(
            "api_bad",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        n_log
            .params
            .insert("msg".to_string(), ParamValue::string("oops"));
        let _ = body_api.add_node(n_log);
        mod_api.init = body_api;

        let rep_api = GraphValidator::validate_module(&mod_api, catalog);
        assert!(
            rep_api.errors().iter().any(|i| i.code == "UNKNOWN_PARAM"),
            "expected UNKNOWN_PARAM on ApiCall, got: {:?}",
            rep_api.errors()
        );

        // 3) 合法无参 chat.SetButtons() 与 chat.SetButtons(captions=...) 均通过
        let mut mod_ok = sample_module();
        let mut body_ok = BlockGraph::new();
        let mut n_clear = Node::new(
            "mc_clear",
            NodeKind::MethodCall {
                object_type: Some("MessengerChat".to_string()),
                method: "SetButtons".to_string(),
            },
        );
        n_clear
            .params
            .insert("target".to_string(), ParamValue::expr("chat"));
        let mut n_list = Node::new(
            "mc_list",
            NodeKind::MethodCall {
                object_type: Some("MessengerChat".to_string()),
                method: "SetButtons".to_string(),
            },
        );
        n_list
            .params
            .insert("target".to_string(), ParamValue::expr("chat"));
        n_list
            .params
            .insert("captions".to_string(), ParamValue::expr("CreateList(\"A\")"));
        let _ = body_ok.add_node(n_clear);
        let _ = body_ok.add_node(n_list);
        let _ = body_ok.add_edge(Edge::flow("e1", "mc_clear", "out_flow", "mc_list", "in_flow"));
        mod_ok.init = body_ok;

        let rep_ok = GraphValidator::validate_module(&mod_ok, catalog);
        assert!(rep_ok.is_ok(), "unexpected errors: {:?}", rep_ok.errors());
    }

    #[test]
    fn test_m1_7_1_bind_local_and_local_functions_validation() {
        let catalog = ApiCatalog::global();

        // 1) 非 Flow / 无 result_var / 保留名 thread / 与 shared_vars 冲突均应报错
        let mut mod_bad = sample_module();
        let mut n_pure = Node::new(
            "pure_bl",
            NodeKind::ApiCall {
                api_id: "global_timediff".to_string(),
            },
        );
        n_pure.result_var = Some("dt".to_string());
        n_pure.bind_local = true;

        let mut n_no_res = Node::new(
            "no_res_bl",
            NodeKind::ApiCall {
                api_id: "create_mission_panel".to_string(),
            },
        );
        n_no_res.bind_local = true;

        let mut n_thread = Node::new(
            "thr_bl",
            NodeKind::ApiCall {
                api_id: "create_mission_panel".to_string(),
            },
        );
        n_thread.result_var = Some("thread".to_string());
        n_thread.bind_local = true;

        let mut n_dup = Node::new(
            "dup_bl",
            NodeKind::ApiCall {
                api_id: "create_mission_panel".to_string(),
            },
        );
        n_dup.result_var = Some("hud".to_string());
        n_dup.bind_local = true;

        let mut init_g = BlockGraph::new();
        let _ = init_g.add_node(n_pure);
        mod_bad.init = init_g;

        let mut flow_init = BlockGraph::new();
        for n in [n_no_res, n_thread, n_dup] {
            let _ = flow_init.add_node(n);
        }
        let _ = flow_init.add_edge(Edge::flow("e1", "no_res_bl", "out_flow", "thr_bl", "in_flow"));
        let _ = flow_init.add_edge(Edge::flow("e2", "thr_bl", "out_flow", "dup_bl", "in_flow"));

        mod_bad.flows.push(MissionFlow {
            id: "f1".to_string(),
            name: "main".to_string(),
            var_name: "main_t".to_string(),
            auto_start: true,
            shared_vars: vec![SharedVarDecl {
                name: "hud".to_string(),
                init: ParamValue::Null,
            }],
            init_body: flow_init,
            local_listeners: vec![],
            phases: vec![PhaseBlock {
                id: "p1".to_string(),
                name: "cp1".to_string(),
                params: vec![],
                body: BlockGraph::new(),
                local_listeners: vec![],
                local_functions: vec![FunctionBlock {
                    id: "lf_dup".to_string(),
                    name: "cp1".to_string(),
                    params: vec![],
                    body: BlockGraph::new(),
                }],
            }],
        });

        let rep = GraphValidator::validate_module(&mod_bad, catalog);
        assert!(rep.errors().iter().any(|i| i.code == "INVALID_BIND_LOCAL"));
        assert!(
            rep.errors()
                .iter()
                .any(|i| i.code == "BIND_LOCAL_MISSING_RESULT_VAR")
        );
        assert!(rep.errors().iter().any(|i| i.code == "RESERVED_SHARED_VAR"));
        assert!(rep.errors().iter().any(|i| i.code == "DUPLICATE_SHARED_VAR"));
        assert!(
            rep.errors()
                .iter()
                .any(|i| i.code == "DUPLICATE_PHASE_LOCAL_LABEL")
        );

        // 2) 不同 PhaseBlock 下允许同名 local_functions，且不污染 ProjectSymbolTable
        let mut mod_iso = sample_module();
        mod_iso.flows.push(MissionFlow {
            id: "f_iso".to_string(),
            name: "iso".to_string(),
            var_name: "iso_t".to_string(),
            auto_start: true,
            shared_vars: vec![],
            init_body: BlockGraph::new(),
            local_listeners: vec![],
            phases: vec![
                PhaseBlock {
                    id: "pa".to_string(),
                    name: "step_a".to_string(),
                    params: vec![],
                    body: BlockGraph::new(),
                    local_listeners: vec![],
                    local_functions: vec![FunctionBlock {
                        id: "cb_a".to_string(),
                        name: "gallery_callback".to_string(),
                        params: vec!["data".to_string()],
                        body: BlockGraph::new(),
                    }],
                },
                PhaseBlock {
                    id: "pb".to_string(),
                    name: "step_b".to_string(),
                    params: vec![],
                    body: BlockGraph::new(),
                    local_listeners: vec![],
                    local_functions: vec![FunctionBlock {
                        id: "cb_b".to_string(),
                        name: "gallery_callback".to_string(),
                        params: vec!["data".to_string()],
                        body: BlockGraph::new(),
                    }],
                },
            ],
        });
        let (syms, sym_issues) = ProjectSymbolTable::from_modules(&[&mod_iso]);
        assert!(sym_issues.is_empty());
        assert!(!syms.contains_top_level("gallery_callback"));
        let rep_iso = GraphValidator::validate_module_with_symbols(&mod_iso, catalog, &syms);
        assert!(rep_iso.is_ok(), "unexpected errors: {:?}", rep_iso.errors());
    }

    #[test]
    fn test_m1_7_2_param_var_warnings_type_check_and_expr_lexer_integration() {
        use crate::graph::v3::ParamBinaryOp;

        let catalog = ApiCatalog::global();
        let mut module = sample_module();
        let mut g = BlockGraph::new();

        // 1) 未声明变量仅 Warning (UNDECLARED_VAR)，不阻塞 is_ok()
        let mut n_log_warn = Node::new(
            "l_warn",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        n_log_warn
            .params
            .insert("output".to_string(), ParamValue::var("dynamic_var"));

        // 2) 已知 Number 变量传给 Boolean 端口报 TYPE_MISMATCH
        let mut n_set_vis = Node::new(
            "m_bad_ty",
            NodeKind::MethodCall {
                object_type: Some("MissionPanel".to_string()),
                method: "SetVisible".to_string(),
            },
        );
        n_set_vis
            .params
            .insert("target".to_string(), ParamValue::var("_this"));
        n_set_vis
            .params
            .insert("visible".to_string(), ParamValue::var("_timediff"));

        // 3) Op 内部嵌套非法 Expr 报错 INVALID_INLINE_EXPR
        let mut n_bad_op = Node::new(
            "l_bad_op",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        n_bad_op.params.insert(
            "output".to_string(),
            ParamValue::binary(
                ParamBinaryOp::Add,
                ParamValue::var("_timediff"),
                ParamValue::expr("[1, 2]"),
            ),
        );

        for n in [n_log_warn, n_set_vis, n_bad_op] {
            let _ = g.add_node(n);
        }
        let _ = g.add_edge(Edge::flow("e1", "l_warn", "out_flow", "m_bad_ty", "in_flow"));
        let _ = g.add_edge(Edge::flow("e2", "m_bad_ty", "out_flow", "l_bad_op", "in_flow"));
        module.init = g;

        let rep = GraphValidator::validate_module(&module, catalog);
        assert!(
            rep.warnings().iter().any(|i| i.code == "UNDECLARED_VAR"),
            "expected UNDECLARED_VAR warning, got: {:?}",
            rep.issues
        );
        assert!(
            !rep.errors().iter().any(|i| i.code == "UNDECLARED_VAR"),
            "UNDECLARED_VAR must be Warning, never Error"
        );
        assert!(rep.errors().iter().any(|i| i.code == "TYPE_MISMATCH"));
        assert!(rep.errors().iter().any(|i| i.code == "INVALID_INLINE_EXPR"));

        // 合法 ParamValue::Var("_timediff") 传给 Number 端口无错误无警告
        let mut ok_mod = sample_module();
        let mut ok_g = BlockGraph::new();
        let mut n_gauge = Node::new(
            "g_ok",
            NodeKind::MethodCall {
                object_type: Some("MissionPanel".to_string()),
                method: "SetGaugeProgress".to_string(),
            },
        );
        n_gauge
            .params
            .insert("target".to_string(), ParamValue::var("_this"));
        n_gauge
            .params
            .insert("progress".to_string(), ParamValue::var("_timediff"));
        let _ = ok_g.add_node(n_gauge);
        ok_mod.init = ok_g;
        let ok_rep = GraphValidator::validate_module(&ok_mod, catalog);
        assert!(ok_rep.is_ok());
        assert!(ok_rep.warnings().is_empty());
    }

    #[test]
    fn test_m1_7_3_macro_spec_and_context_validation() {
        let catalog = ApiCatalog::global();
        let mut module = sample_module();

        // Unknown macro, missing required param, unknown param in phase
        let mut g_bad = BlockGraph::new();
        let n_unknown = Node::new(
            "n_unk",
            NodeKind::Macro {
                macro_id: "nonexistent_macro".to_string(),
            },
        );
        let mut n_wait_bad = Node::new(
            "n_wb",
            NodeKind::Macro {
                macro_id: "wait_seconds".to_string(),
            },
        );
        n_wait_bad
            .params
            .insert("extra".to_string(), ParamValue::number(1.0));
        let mut n_bad_type = Node::new(
            "n_w_bad_type",
            NodeKind::Macro {
                macro_id: "wait_seconds".to_string(),
            },
        );
        n_bad_type
            .params
            .insert("seconds".to_string(), ParamValue::string("abc"));
        for n in [n_unknown, n_wait_bad, n_bad_type] {
            let _ = g_bad.add_node(n);
        }
        let _ = g_bad.add_edge(Edge::flow("e1", "n_unk", "out_flow", "n_wb", "in_flow"));
        let _ = g_bad.add_edge(Edge::flow("e2", "n_wb", "out_flow", "n_w_bad_type", "in_flow"));

        module.flows = vec![MissionFlow {
            id: "f1".to_string(),
            name: "main".to_string(),
            var_name: "main_thread".to_string(),
            auto_start: true,
            shared_vars: vec![],
            init_body: BlockGraph::new(),
            local_listeners: vec![],
            phases: vec![PhaseBlock {
                id: "p1".to_string(),
                name: "step1".to_string(),
                params: vec![],
                body: g_bad,
                local_listeners: vec![],
                local_functions: vec![],
            }],
        }];

        let rep = GraphValidator::validate_module(&module, catalog);
        for code in ["UNKNOWN_MACRO", "MISSING_REQUIRED_PARAM", "UNKNOWN_PARAM", "TYPE_MISMATCH"] {
            let err = rep.errors().into_iter().find(|i| i.code == code);
            assert!(err.is_some(), "expected `{code}` error, got: {:?}", rep.issues);
            if code != "UNKNOWN_MACRO"
                && let Some(issue) = err
            {
                assert!(
                    issue.edge_id.is_none(),
                    "macro param error `{code}` must not pollute edge_id, got: {:?}",
                    issue.edge_id
                );
            }
        }
    }

    #[test]
    fn test_p1_1_rejects_async_macro_in_phase_with_local_listeners_or_functions() {
        let catalog = ApiCatalog::global();
        let make_wait_phase = |with_listener: bool, with_func: bool| {
            let mut body = BlockGraph::new();
            let mut n_wait = Node::new(
                "n_w",
                NodeKind::Macro {
                    macro_id: "wait_seconds".to_string(),
                },
            );
            n_wait
                .params
                .insert("seconds".to_string(), ParamValue::number(1.0));
            let _ = body.add_node(n_wait);

            let local_listeners = if with_listener {
                vec![ListenerBlock {
                    id: "ll1".to_string(),
                    name: "local_tick".to_string(),
                    kind: SpawnListenerKind::Listener,
                    event_name: None,
                    auto_spawn: false,
                    var_name: None,
                    params: vec![],
                    body: BlockGraph::new(),
                }]
            } else {
                vec![]
            };
            let local_functions = if with_func {
                vec![FunctionBlock {
                    id: "lf1".to_string(),
                    name: "local_cb".to_string(),
                    params: vec![],
                    body: BlockGraph::new(),
                }]
            } else {
                vec![]
            };

            let mut m = sample_module();
            m.flows = vec![MissionFlow {
                id: "f1".to_string(),
                name: "main".to_string(),
                var_name: "main_thread".to_string(),
                auto_start: true,
                shared_vars: vec![],
                init_body: BlockGraph::new(),
                local_listeners: vec![],
                phases: vec![PhaseBlock {
                    id: "p1".to_string(),
                    name: "step1".to_string(),
                    params: vec![],
                    body,
                    local_listeners,
                    local_functions,
                }],
            }];
            m
        };

        for m in [make_wait_phase(true, false), make_wait_phase(false, true)] {
            let rep = GraphValidator::validate_module(&m, catalog);
            assert!(
                rep.errors()
                    .iter()
                    .any(|i| i.code == "INVALID_ASYNC_MACRO_CONTEXT"),
                "expected INVALID_ASYNC_MACRO_CONTEXT, got: {:?}",
                rep.issues
            );
        }
    }
}
