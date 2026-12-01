//! v3 图内核验证器（`GraphValidator`）、`.code` 标识符校验与多文件工程符号表

use super::edge::{Edge, EdgeKind};
use super::module::{BlockGraph, ListenerBlock, MissionFlow, MissionModule};
use super::node::{Node, NodeKind};
use super::value::{ParamValue, PortType};
use crate::api::catalog::ApiCatalog;
use crate::error::FlowError;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

const CODE_RESERVED_WORDS: &[&str] = &[
    "if", "elseif", "else", "while", "for", "in", "break", "return", "true", "false", "null",
];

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

/// 多 `.code` 文件共享的顶层符号表（同一工程内共享全局标签命名空间）
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSymbolTable {
    /// 顶层标签名 -> 定义所在模块 ID
    pub top_level_labels: HashMap<String, String>,
}

impl ProjectSymbolTable {
    /// 由工程内全部模块汇总构建顶层符号表，并检测跨模块/模块内顶层重名冲突
    pub fn from_modules(modules: &[&MissionModule]) -> (Self, Vec<ValidationIssue>) {
        let mut table = Self::default();
        let mut issues = Vec::new();

        for module in modules {
            for flow in &module.flows {
                table.insert_top_level(&flow.name, &module.id, &flow.id, &mut issues);
            }
            for func in &module.functions {
                table.insert_top_level(&func.name, &module.id, &func.id, &mut issues);
            }
            for listener in &module.listeners {
                table.insert_top_level(&listener.name, &module.id, &listener.id, &mut issues);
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

    /// 检查给定名称是否为工程中已定义的顶层标签
    pub fn contains_top_level(&self, label: &str) -> bool {
        self.top_level_labels.contains_key(label)
    }

    /// 查询顶层标签所属的模块 ID
    pub fn module_of(&self, label: &str) -> Option<&str> {
        self.top_level_labels.get(label).map(String::as_str)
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
}

fn validate_module_contents(
    module: &MissionModule,
    ctx: &mut ValidationCtx<'_>,
    check_local_top_level_dups: bool,
) {
    if check_local_top_level_dups {
        let mut seen = HashSet::new();
        for flow in &module.flows {
            if !seen.insert(flow.name.as_str()) {
                ctx.error(
                    "DUPLICATE_TOP_LEVEL_LABEL",
                    format!("duplicate top-level label `{}` in module `{}`", flow.name, module.id),
                    Some(&flow.id),
                    None,
                    None,
                );
            }
        }
        for func in &module.functions {
            if !seen.insert(func.name.as_str()) {
                ctx.error(
                    "DUPLICATE_TOP_LEVEL_LABEL",
                    format!("duplicate top-level label `{}` in module `{}`", func.name, module.id),
                    Some(&func.id),
                    None,
                    None,
                );
            }
        }
        for listener in &module.listeners {
            if !seen.insert(listener.name.as_str()) {
                ctx.error(
                    "DUPLICATE_TOP_LEVEL_LABEL",
                    format!(
                        "duplicate top-level label `{}` in module `{}`",
                        listener.name, module.id
                    ),
                    Some(&listener.id),
                    None,
                    None,
                );
            }
        }
    }

    let empty_scope = HashSet::new();
    validate_block_graph(
        &module.init,
        &format!("{}:init", module.id),
        &empty_scope,
        ctx,
    );

    for flow in &module.flows {
        validate_mission_flow(flow, ctx);
    }

    for func in &module.functions {
        ctx.check_ident(&func.name, "function label", Some(&func.id), None);
        validate_param_name_list(&func.params, &func.id, ctx);
        validate_block_graph(&func.body, &func.id, &empty_scope, ctx);
    }

    for listener in &module.listeners {
        validate_listener_block(listener, &empty_scope, ctx);
    }
}

fn validate_mission_flow(flow: &MissionFlow, ctx: &mut ValidationCtx<'_>) {
    ctx.check_ident(&flow.name, "flow label", Some(&flow.id), None);
    ctx.check_ident(&flow.var_name, "flow variable", Some(&flow.id), None);

    let mut seen_shared = HashSet::new();
    for var in &flow.shared_vars {
        ctx.check_ident(&var.name, "shared variable", Some(&flow.id), None);
        if !seen_shared.insert(var.name.as_str()) {
            ctx.error(
                "DUPLICATE_SHARED_VAR",
                format!("duplicate shared variable `{}` in flow `{}`", var.name, flow.name),
                Some(&flow.id),
                None,
                None,
            );
        }
        if let ParamValue::Expr(raw) = &var.init
            && raw.trim().is_empty()
        {
            ctx.error(
                "EMPTY_INLINE_EXPR",
                format!("shared variable `{}` has empty inline expression", var.name),
                Some(&flow.id),
                None,
                None,
            );
        }
    }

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
        ctx,
    );

    for listener in &flow.local_listeners {
        validate_listener_block(listener, &flow_scope_labels, ctx);
    }

    for phase in &flow.phases {
        ctx.check_ident(&phase.name, "phase label", Some(&phase.id), None);
        validate_param_name_list(&phase.params, &phase.id, ctx);

        let mut phase_scope = flow_scope_labels.clone();
        let mut phase_listener_names = HashSet::new();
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
            phase_scope.insert(local_listener.name.clone());
        }

        validate_block_graph(&phase.body, &phase.id, &phase_scope, ctx);
        for local_listener in &phase.local_listeners {
            validate_listener_block(local_listener, &phase_scope, ctx);
        }
    }
}

fn validate_listener_block(
    listener: &ListenerBlock,
    visible_labels: &HashSet<String>,
    ctx: &mut ValidationCtx<'_>,
) {
    ctx.check_ident(&listener.name, "listener label", Some(&listener.id), None);
    if listener.auto_spawn
        && let Some(var_name) = &listener.var_name
    {
        ctx.check_ident(var_name, "listener variable", Some(&listener.id), None);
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
    validate_block_graph(&listener.body, &listener.id, visible_labels, ctx);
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
        validate_node(node, graph, &node_map, block_id, visible_labels, ctx);
    }

    validate_edges(graph, &node_map, block_id, ctx);
    detect_cycles(graph, EdgeKind::Flow, block_id, ctx);
    detect_cycles(graph, EdgeKind::Data, block_id, ctx);

    let has_flow_nodes = graph
        .nodes
        .iter()
        .any(|n| !n.is_auxiliary() && n.has_any_flow_port(ctx.catalog));
    if has_flow_nodes && graph.entry_node_id(ctx.catalog).is_none() {
        ctx.error(
            "NO_ENTRY_NODE",
            format!("block `{block_id}` contains flow nodes but has no entry node without incoming flow edge"),
            Some(block_id),
            None,
            None,
        );
    }
}

fn validate_node(
    node: &Node,
    graph: &BlockGraph,
    node_map: &HashMap<&str, &Node>,
    block_id: &str,
    visible_labels: &HashSet<String>,
    ctx: &mut ValidationCtx<'_>,
) {
    if let Some(res_var) = &node.result_var {
        ctx.check_ident(res_var, "result variable", Some(block_id), Some(&node.id));
    }

    match &node.kind {
        NodeKind::For { var } => {
            ctx.check_ident(var, "for loop variable", Some(block_id), Some(&node.id));
        }
        NodeKind::GlobalVar { name, .. } => {
            ctx.check_ident(name, "global variable", Some(block_id), Some(&node.id));
        }
        NodeKind::LocalVar { name, .. } => {
            ctx.check_ident(name, "local variable", Some(block_id), Some(&node.id));
        }
        NodeKind::SetVar { target, .. } => {
            validate_lvalue_target(target, block_id, &node.id, ctx);
        }
        NodeKind::ApiCall { api_id } => {
            if ctx.catalog.get(api_id).is_none() {
                ctx.error(
                    "UNKNOWN_API_ID",
                    format!("unknown ApiCatalog id `{api_id}` on node `{}`", node.id),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
            }
        }
        NodeKind::MethodCall {
            object_type,
            method,
        } => {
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
            } else if let Some(obj) = object_type
                && obj != "Thread"
            {
                let exists = ctx
                    .catalog
                    .methods_for_object(obj)
                    .iter()
                    .any(|e| e.code_name == *method);
                if !exists {
                    ctx.error(
                        "UNKNOWN_OBJECT_METHOD",
                        format!("object `{obj}` has no official method `{method}`"),
                        Some(block_id),
                        Some(&node.id),
                        None,
                    );
                }
            }
        }
        NodeKind::Goto {
            thread_expr,
            target_label,
        } => {
            ctx.check_ident(target_label, "goto target label", Some(block_id), Some(&node.id));
            let is_current_thread = matches!(
                thread_expr.as_deref().map(str::trim),
                None | Some("") | Some("thread") | Some("_this")
            );
            if is_current_thread
                && is_valid_code_ident(target_label)
                && !visible_labels.contains(target_label)
                && !ctx.symbols.contains_top_level(target_label)
            {
                ctx.error(
                    "UNRESOLVED_LABEL",
                    format!("goto target label `{target_label}` not found in current scope or project"),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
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
        }
        NodeKind::If { .. }
        | NodeKind::While
        | NodeKind::Break
        | NodeKind::Return { .. }
        | NodeKind::RawCode { .. }
        | NodeKind::StateQuery { .. }
        | NodeKind::LiteralOrExpr { .. }
        | NodeKind::Macro { .. }
        | NodeKind::Comment { .. }
        | NodeKind::Group { .. } => {}
    }

    for (param_key, param_val) in &node.params {
        validate_param_value(node, param_key, param_val, node_map, block_id, ctx);
    }
}

fn validate_lvalue_target(
    target: &str,
    block_id: &str,
    node_id: &str,
    ctx: &mut ValidationCtx<'_>,
) {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        ctx.error(
            "INVALID_LVALUE",
            format!("SetVar node `{node_id}` has empty assignment target"),
            Some(block_id),
            Some(node_id),
            None,
        );
        return;
    }
    let root = trimmed
        .split(['.', '['])
        .next()
        .unwrap_or(trimmed);
    if !is_valid_code_ident(root) {
        ctx.error(
            "INVALID_IDENTIFIER",
            format!("SetVar target root `{root}` is not a valid .code identifier"),
            Some(block_id),
            Some(node_id),
            None,
        );
    }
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

fn validate_param_value(
    node: &Node,
    param_key: &str,
    value: &ParamValue,
    node_map: &HashMap<&str, &Node>,
    block_id: &str,
    ctx: &mut ValidationCtx<'_>,
) {
    match value {
        ParamValue::Expr(raw) => {
            if raw.trim().is_empty() {
                ctx.error(
                    "EMPTY_INLINE_EXPR",
                    format!("param `{}` on node `{}` has empty inline expression", param_key, node.id),
                    Some(block_id),
                    Some(&node.id),
                    None,
                );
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
            if let Some(target_port) = node.find_input_port(ctx.catalog, param_key)
                && !PortType::is_compatible(source_port.port_type, target_port.port_type)
            {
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
            }
        }
        ParamValue::List(items) => {
            for item in items {
                validate_param_value(node, param_key, item, node_map, block_id, ctx);
            }
        }
        ParamValue::Map(entries) => {
            for (_, v) in entries {
                validate_param_value(node, param_key, v, node_map, block_id, ctx);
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
    let mut flow_out_counts: HashMap<(&str, &str), usize> = HashMap::new();

    for edge in &graph.edges {
        validate_single_edge(
            edge,
            node_map,
            block_id,
            &mut data_in_counts,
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
            }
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
            if let (Some(from_obj), Some(to_obj)) = (&from_port.object_type, &to_port.object_type)
                && from_obj != to_obj
                && to_obj != "Common"
                && to_port.port_type != PortType::Any
                && from_port.port_type != PortType::Any
            {
                ctx.error(
                    "OBJECT_TYPE_MISMATCH",
                    format!(
                        "data edge `{}` object type mismatch: `{from_obj}` -> `{to_obj}`",
                        edge.id
                    ),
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

    for edge in &graph.edges {
        if edge.kind != kind {
            continue;
        }
        let from = edge.from.node.as_str();
        let to = edge.to.node.as_str();
        if !active_nodes.contains(from) || !active_nodes.contains(to) || from == to {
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
                target_label: "cp2".to_string(),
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
                    },
                    PhaseBlock {
                        id: "phase_cp2".to_string(),
                        name: "cp2".to_string(),
                        params: vec![],
                        body: cp2_body,
                        local_listeners: vec![],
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
                    target_label: "cp2".to_string(),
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
        let _ = ok_body.add_node(Node::new(
            "n_rand",
            NodeKind::ApiCall {
                api_id: "get_random_position".to_string(),
            },
        ));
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
        let _ = init_a.add_node(Node::new(
            "sp_common",
            NodeKind::SpawnListener {
                listener_kind: SpawnListenerKind::Listener,
                target_label: Some("common_tick".to_string()),
                event_name: None,
            },
        ));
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
}
