//! v3 编译器核心：`MissionModule` → `CodeModule`（AST）→ `.code` 文本
//!
//! 完整编译管线：
//! `GraphValidator::validate_*` → [`lower_module_to_ast`] → [`CodeEmitter::emit`]

use super::ast::{
    AssignOp as AstAssignOp, BinaryOp as AstBinaryOp, CallArg, CodeExpr, CodeLValue, CodeModule,
    CodeStmt, LabelDef, UnaryOp as AstUnaryOp,
};
use super::emitter::CodeEmitter;
use super::macro_expand::{
    LoweringContext, MacroExpansionInput, collect_ident_refs_in_stmts, lookup_macro_expander,
};
use crate::api::catalog::{ApiCatalog, ApiDefaultValue, ApiEntry, ApiEntryKind, ArgStyle};
use crate::error::{FlowError, Result};
use crate::graph::v3::{
    AssignOp as GraphAssignOp, BlockGraph, CosplayCheckMode, EdgeKind, GraphValidator,
    ListenerBlock, MissionFlow, MissionModule, Node, NodeKind, ParamBinaryOp, ParamExpr,
    ParamUnaryOp, ParamValue, ProjectSymbolTable, StateQueryKind, is_valid_code_ident,
    lookup_macro_spec,
};
use std::collections::{HashMap, HashSet};

/// 将已验证或待编译的 v3 [`MissionModule`] 降级为权威 `.code` AST（[`CodeModule`]）
pub fn lower_module_to_ast(module: &MissionModule, catalog: &ApiCatalog) -> Result<CodeModule> {
    let mut macro_ctx = LoweringContext::from_module(module);
    lower_module_to_ast_inner(module, catalog, &mut macro_ctx)
}

/// 在多文件工程符号表上下文下将 [`MissionModule`] 降级为权威 `.code` AST（保留跨文件符号避免临时符号碰撞）
pub fn lower_module_to_ast_with_symbols(
    module: &MissionModule,
    catalog: &ApiCatalog,
    symbols: &ProjectSymbolTable,
) -> Result<CodeModule> {
    let mut macro_ctx = LoweringContext::from_module(module);
    macro_ctx.reserve_project_symbols(symbols);
    lower_module_to_ast_inner(module, catalog, &mut macro_ctx)
}

fn lower_module_to_ast_inner(
    module: &MissionModule,
    catalog: &ApiCatalog,
    macro_ctx: &mut LoweringContext,
) -> Result<CodeModule> {
    let mut stmts = Vec::new();
    let empty_shared = HashSet::new();

    // 1. 模块顶层 0 缩进初始化块
    let mut init_stmts =
        lower_block_graph_with_ctx(&module.init, catalog, "_this", &empty_shared, &[], false, macro_ctx)?;
    stmts.append(&mut init_stmts);

    // 2. 自动启动的主线程声明：var_name = CreateThread("flow_name")
    for flow in &module.flows {
        if flow.auto_start {
            stmts.push(CodeStmt::Assign {
                target: CodeLValue::ident(&flow.var_name),
                op: AstAssignOp::Assign,
                value: CodeExpr::call("CreateThread", vec![CallArg::pos(CodeExpr::string(&flow.name))]),
            });
        }
    }

    // 3. 自动启动的顶层监听器声明
    for listener in &module.listeners {
        if listener.auto_spawn {
            stmts.push(build_listener_spawn_stmt(listener, false));
        }
    }

    // 4. 顶层 MissionFlow 状态机
    for flow in &module.flows {
        if !stmts.is_empty() {
            stmts.push(CodeStmt::BlankLine);
        }
        stmts.push(CodeStmt::Label(lower_mission_flow(flow, catalog, macro_ctx)?));
    }

    // 5. 独立可复用函数 / 通用回调标签（不生成 CreateThread，也不注入 thread = _this）
    for func in &module.functions {
        if !stmts.is_empty() {
            stmts.push(CodeStmt::BlankLine);
        }
        let body = lower_block_graph_with_ctx(
            &func.body,
            catalog,
            "_this",
            &empty_shared,
            &func.params,
            false,
            macro_ctx,
        )?;
        stmts.push(CodeStmt::Label(LabelDef::new(&func.name, body)));
    }

    // 6. 顶层独立监听器标签（不注入 thread = _this）
    for listener in &module.listeners {
        if !stmts.is_empty() {
            stmts.push(CodeStmt::BlankLine);
        }
        let body = lower_block_graph_with_ctx(
            &listener.body,
            catalog,
            "_this",
            &empty_shared,
            &listener.params,
            false,
            macro_ctx,
        )?;
        stmts.push(CodeStmt::Label(LabelDef::new(&listener.name, body)));
    }

    Ok(CodeModule::new(stmts))
}

/// 验证并编译单个 [`MissionModule`] 为 `.code` 文本
pub fn compile_module(module: &MissionModule, catalog: &ApiCatalog) -> Result<String> {
    let report = GraphValidator::validate_module(module, catalog);
    if !report.is_ok() {
        return Err(format_validation_error(&report.errors()));
    }
    let ast = lower_module_to_ast(module, catalog)?;
    Ok(CodeEmitter::emit(&ast))
}

/// 在多文件工程符号表上下文下验证并编译 [`MissionModule`] 为 `.code` 文本
pub fn compile_module_with_symbols(
    module: &MissionModule,
    catalog: &ApiCatalog,
    symbols: &ProjectSymbolTable,
) -> Result<String> {
    let report = GraphValidator::validate_module_with_symbols(module, catalog, symbols);
    if !report.is_ok() {
        return Err(format_validation_error(&report.errors()));
    }
    let ast = lower_module_to_ast_with_symbols(module, catalog, symbols)?;
    Ok(CodeEmitter::emit(&ast))
}

fn format_validation_error(errors: &[&crate::graph::v3::ValidationIssue]) -> FlowError {
    let joined = errors
        .iter()
        .map(|i| format!("[{}] {}", i.code, i.message))
        .collect::<Vec<_>>()
        .join("; ");
    FlowError::Validation(joined)
}

fn lower_mission_flow(
    flow: &MissionFlow,
    catalog: &ApiCatalog,
    macro_ctx: &mut LoweringContext,
) -> Result<LabelDef> {
    let mut body = Vec::new();
    let mut flow_shared_vars: HashSet<String> = HashSet::from(["thread".to_string()]);
    for var in &flow.shared_vars {
        flow_shared_vars.insert(var.name.clone());
    }
    for listener in &flow.local_listeners {
        if listener.auto_spawn
            && let Some(vn) = &listener.var_name
            && !vn.trim().is_empty()
        {
            flow_shared_vars.insert(vn.trim().to_string());
        }
    }
    for node in &flow.init_body.nodes {
        if node.bind_local
            && let Some(res) = &node.result_var
            && !res.trim().is_empty()
        {
            flow_shared_vars.insert(res.trim().to_string());
        }
    }

    // 状态机主标签首行使用 Local() 隔离作用域，防止同名 thread 向上透写覆盖其他流程句柄
    body.push(CodeStmt::ExprStmt(CodeExpr::call(
        "Local",
        vec![
            CallArg::pos(CodeExpr::string("thread")),
            CallArg::pos(CodeExpr::ident("_this")),
        ],
    )));

    // 跨阶段持久共享变量初始化（使用 Local() 阻断向全局作用域透写）
    for var in &flow.shared_vars {
        let init_expr = lower_standalone_param_value(&var.init);
        body.push(CodeStmt::ExprStmt(CodeExpr::call(
            "Local",
            vec![
                CallArg::pos(CodeExpr::string(&var.name)),
                CallArg::pos(init_expr),
            ],
        )));
    }

    // 主标签级 auto_spawn 监听器置于 init_body 之前，避免 init_body 提前 return 跳过监听器启动
    for listener in &flow.local_listeners {
        if listener.auto_spawn {
            body.push(build_listener_spawn_stmt(listener, true));
        }
    }

    // 若存在阶段且 init_body 并非全路径必跳当前线程，先设默认首阶段跳转再执行 init_body，
    // 以便 init_body 中的条件/分支 Goto 在同帧内正确覆写默认目标而非被尾部自动跳转覆盖
    let always_gotos = init_body_always_gotos_current_thread(&flow.init_body, catalog);
    if !always_gotos && let Some(first_phase) = flow.phases.first() {
        body.push(CodeStmt::ExprStmt(CodeExpr::ident("thread").method_call(
            "Goto",
            vec![CallArg::pos(CodeExpr::string(&first_phase.name))],
        )));
    }

    // 主标签初始化流（仅无 phases 的单段流程允许在此展开异步续接宏）
    let mut init_stmts = lower_block_graph_with_ctx(
        &flow.init_body,
        catalog,
        "thread",
        &flow_shared_vars,
        &[],
        flow.phases.is_empty(),
        macro_ctx,
    )?;
    body.append(&mut init_stmts);

    // 无阶段状态机产生的续接子标签挂在主标签顶层之下
    for sublabel in macro_ctx.take_sublabels() {
        body.push(CodeStmt::Label(sublabel));
    }

    // 绑定在状态机主标签作用域内的嵌套监听器标签体
    for listener in &flow.local_listeners {
        let listener_body = lower_block_graph_with_ctx(
            &listener.body,
            catalog,
            "thread",
            &flow_shared_vars,
            &listener.params,
            false,
            macro_ctx,
        )?;
        body.push(CodeStmt::Label(LabelDef::new(&listener.name, listener_body)));
    }

    // 嵌套阶段子标签
    for phase in &flow.phases {
        let mut phase_body = Vec::new();
        // 阶段级 auto_spawn 监听器前置，防止 phase.body 内早期 return 跳过监听器启动
        for local_listener in &phase.local_listeners {
            if local_listener.auto_spawn {
                phase_body.push(build_listener_spawn_stmt(local_listener, true));
            }
        }
        let phase_allows_async =
            phase.local_listeners.is_empty() && phase.local_functions.is_empty();
        let mut body_stmts = lower_block_graph_with_ctx(
            &phase.body,
            catalog,
            "thread",
            &flow_shared_vars,
            &phase.params,
            phase_allows_async,
            macro_ctx,
        )?;
        phase_body.append(&mut body_stmts);
        for local_listener in &phase.local_listeners {
            let listener_body = lower_block_graph_with_ctx(
                &local_listener.body,
                catalog,
                "thread",
                &flow_shared_vars,
                &local_listener.params,
                false,
                macro_ctx,
            )?;
            phase_body.push(CodeStmt::Label(LabelDef::new(
                &local_listener.name,
                listener_body,
            )));
        }
        for local_fn in &phase.local_functions {
            let fn_body = lower_block_graph_with_ctx(
                &local_fn.body,
                catalog,
                "thread",
                &flow_shared_vars,
                &local_fn.params,
                false,
                macro_ctx,
            )?;
            phase_body.push(CodeStmt::Label(LabelDef::new(&local_fn.name, fn_body)));
        }
        body.push(CodeStmt::Label(LabelDef::new(&phase.name, phase_body)));

        // 该阶段内部宏产生的伴生续接子标签直接作为同级子标签挂载在状态机主标签下
        for sublabel in macro_ctx.take_sublabels() {
            body.push(CodeStmt::Label(sublabel));
        }
    }

    Ok(LabelDef::new(&flow.name, body))
}

fn find_next_flow_edge(graph: &BlockGraph, node_id: &str, port_id: &str) -> Option<String> {
    graph
        .edges
        .iter()
        .find(|e| e.kind == EdgeKind::Flow && e.from.node == node_id && e.from.port == port_id)
        .map(|e| e.to.node.clone())
}

fn init_body_always_gotos_current_thread(graph: &BlockGraph, catalog: &ApiCatalog) -> bool {
    let Some(entry_id) = graph.entry_node_id(catalog) else {
        return false;
    };
    let visited = HashSet::new();
    flow_chain_always_gotos_current_thread(entry_id, graph, &visited)
}

fn flow_chain_always_gotos_current_thread(
    start_id: &str,
    graph: &BlockGraph,
    parent_visited: &HashSet<String>,
) -> bool {
    let mut visited = parent_visited.clone();
    let mut current = Some(start_id.to_string());

    while let Some(node_id) = current {
        if !visited.insert(node_id.clone()) {
            return false;
        }
        let Some(node) = graph.get_node(&node_id) else {
            return false;
        };
        match &node.kind {
            NodeKind::Goto { thread_expr, .. } => {
                let has_custom_thread = graph.edges.iter().any(|e| {
                    e.kind == EdgeKind::Data && e.to.node == node.id && e.to.port == "thread"
                }) || node
                    .params
                    .get("thread")
                    .is_some_and(|v| !matches!(v, ParamValue::Null));
                let is_current_thread = !has_custom_thread
                    && matches!(
                        thread_expr.as_deref().map(str::trim),
                        None | Some("") | Some("thread") | Some("_this")
                    );
                if is_current_thread {
                    return true;
                }
                current = find_next_flow_edge(graph, &node.id, "out_flow");
            }
            NodeKind::Break | NodeKind::Return { .. } => return false,
            NodeKind::If { elseif_count } => {
                let true_branch_ok = find_next_flow_edge(graph, &node.id, "out_true").is_some_and(
                    |target| flow_chain_always_gotos_current_thread(&target, graph, &visited),
                );
                let elseifs_ok = (0..*elseif_count).all(|i| {
                    find_next_flow_edge(graph, &node.id, &format!("elseif_{i}")).is_some_and(
                        |target| flow_chain_always_gotos_current_thread(&target, graph, &visited),
                    )
                });
                let false_branch_ok = find_next_flow_edge(graph, &node.id, "out_false")
                    .is_some_and(|target| {
                        flow_chain_always_gotos_current_thread(&target, graph, &visited)
                    });
                if true_branch_ok && elseifs_ok && false_branch_ok {
                    return true;
                }
                current = find_next_flow_edge(graph, &node.id, "out_next");
            }
            NodeKind::While | NodeKind::For { .. } => {
                current = find_next_flow_edge(graph, &node.id, "out_next");
            }
            _ => {
                current = find_next_flow_edge(graph, &node.id, "out_flow");
            }
        }
    }
    false
}

fn build_listener_spawn_stmt(listener: &ListenerBlock, use_local: bool) -> CodeStmt {
    let mut args = vec![CallArg::pos(CodeExpr::string(&listener.name))];
    if listener.kind.is_event()
        && let Some(evt) = &listener.event_name
    {
        args.push(CallArg::pos(CodeExpr::string(evt)));
    }
    let call_expr = CodeExpr::call(listener.kind.code_name(), args);
    match &listener.var_name {
        Some(var_name) if !var_name.trim().is_empty() => {
            if use_local {
                CodeStmt::ExprStmt(CodeExpr::call(
                    "Local",
                    vec![
                        CallArg::pos(CodeExpr::string(var_name.trim())),
                        CallArg::pos(call_expr),
                    ],
                ))
            } else {
                CodeStmt::Assign {
                    target: CodeLValue::ident(var_name.trim()),
                    op: AstAssignOp::Assign,
                    value: call_expr,
                }
            }
        }
        _ => CodeStmt::ExprStmt(call_expr),
    }
}

fn lower_block_graph_with_ctx(
    graph: &BlockGraph,
    catalog: &ApiCatalog,
    default_thread_expr: &str,
    flow_shared_vars: &HashSet<String>,
    initial_params: &[String],
    allow_async_macros: bool,
    macro_ctx: &mut LoweringContext,
) -> Result<Vec<CodeStmt>> {
    let Some(entry_id) = graph.entry_node_id(catalog) else {
        return Ok(Vec::new());
    };
    let mut lowerer = BlockLowerer::new(
        graph,
        catalog,
        default_thread_expr,
        flow_shared_vars,
        initial_params,
        allow_async_macros,
    );
    let mut stmts = lowerer.lower_flow_chain(entry_id, None, macro_ctx)?;
    for listener in lowerer.companion_listeners {
        stmts.push(CodeStmt::Label(listener));
    }
    Ok(stmts)
}

struct BlockLowerer<'a> {
    graph: &'a BlockGraph,
    catalog: &'a ApiCatalog,
    default_thread_expr: &'a str,
    flow_shared_vars: &'a HashSet<String>,
    allow_async_macros: bool,
    referenced_outputs: HashSet<(String, String)>,
    bound_outputs: HashMap<(String, String), String>,
    visited_flow: HashSet<String>,
    eval_stack: HashSet<String>,
    local_defined_vars: Vec<String>,
    continuation_tails: Vec<(Option<String>, Option<String>)>,
    if_depth: usize,
    terminated_by_async_macro: bool,
    companion_listeners: Vec<LabelDef>,
}

impl<'a> BlockLowerer<'a> {
    fn new(
        graph: &'a BlockGraph,
        catalog: &'a ApiCatalog,
        default_thread_expr: &'a str,
        flow_shared_vars: &'a HashSet<String>,
        initial_params: &[String],
        allow_async_macros: bool,
    ) -> Self {
        let mut referenced_outputs = HashSet::new();
        for edge in &graph.edges {
            if edge.kind == EdgeKind::Data {
                referenced_outputs.insert((edge.from.node.clone(), edge.from.port.clone()));
            }
        }
        for node in &graph.nodes {
            for val in node.params.values() {
                collect_param_refs(val, &mut referenced_outputs);
            }
        }
        let mut lowerer = Self {
            graph,
            catalog,
            default_thread_expr,
            flow_shared_vars,
            allow_async_macros,
            referenced_outputs,
            bound_outputs: HashMap::new(),
            visited_flow: HashSet::new(),
            eval_stack: HashSet::new(),
            local_defined_vars: Vec::new(),
            continuation_tails: Vec::new(),
            if_depth: 0,
            terminated_by_async_macro: false,
            companion_listeners: Vec::new(),
        };
        for param in initial_params {
            lowerer.record_local_var(param);
        }
        lowerer
    }

    fn record_local_var(&mut self, var: &str) {
        let trimmed = var.trim();
        if is_valid_code_ident(trimmed)
            && !is_builtin_reserved_var(trimmed)
            && !self.flow_shared_vars.contains(trimmed)
            && !self.local_defined_vars.iter().any(|existing| existing == trimmed)
        {
            self.local_defined_vars.push(trimmed.to_string());
        }
    }

    fn lower_flow_chain(
        &mut self,
        start_node_id: &str,
        stop_node_id: Option<&str>,
        macro_ctx: &mut LoweringContext,
    ) -> Result<Vec<CodeStmt>> {
        if self.if_depth == 0 {
            self.terminated_by_async_macro = false;
        }
        let mut stmts = Vec::new();
        let mut current = Some(start_node_id.to_string());

        while let Some(node_id) = current {
            if stop_node_id == Some(node_id.as_str()) {
                break;
            }
            if !self.visited_flow.insert(node_id.clone()) {
                break;
            }

            let Some(node) = self.graph.get_node(&node_id) else {
                return Err(FlowError::NodeNotFound(node_id));
            };

            current = self.lower_flow_node(node, stop_node_id, macro_ctx, &mut stmts)?;
        }

        Ok(stmts)
    }

    fn lower_flow_node(
        &mut self,
        node: &Node,
        stop_node_id: Option<&str>,
        macro_ctx: &mut LoweringContext,
        out: &mut Vec<CodeStmt>,
    ) -> Result<Option<String>> {
        match &node.kind {
            NodeKind::If { elseif_count } => {
                let cond = self
                    .resolve_optional_input(node, "cond")?
                    .unwrap_or(CodeExpr::Bool(false));
                let next_target = self.next_flow_target(&node.id, "out_next");
                let branch_stop = next_target.as_deref().or(stop_node_id);

                let saved_bindings = self.bound_outputs.clone();
                let saved_locals = self.local_defined_vars.clone();
                if let Some(ref nt) = next_target {
                    self.continuation_tails
                        .push((Some(nt.clone()), stop_node_id.map(str::to_string)));
                }
                self.if_depth += 1;

                let then_body = match self.next_flow_target(&node.id, "out_true") {
                    Some(target) => self.lower_flow_chain(&target, branch_stop, macro_ctx)?,
                    None => Vec::new(),
                };

                let mut elseifs = Vec::new();
                for i in 0..*elseif_count {
                    self.bound_outputs = saved_bindings.clone();
                    self.local_defined_vars = saved_locals.clone();
                    let ei_cond = self
                        .resolve_optional_input(node, &format!("elseif_cond_{i}"))?
                        .unwrap_or(CodeExpr::Bool(false));
                    let ei_body = match self.next_flow_target(&node.id, &format!("elseif_{i}")) {
                        Some(target) => self.lower_flow_chain(&target, branch_stop, macro_ctx)?,
                        None => Vec::new(),
                    };
                    elseifs.push((ei_cond, ei_body));
                }

                self.bound_outputs = saved_bindings.clone();
                self.local_defined_vars = saved_locals.clone();
                let else_body = match self.next_flow_target(&node.id, "out_false") {
                    Some(target) => Some(self.lower_flow_chain(&target, branch_stop, macro_ctx)?),
                    None => None,
                };

                self.if_depth -= 1;
                if next_target.is_some() {
                    self.continuation_tails.pop();
                }
                self.bound_outputs = saved_bindings;
                self.local_defined_vars = saved_locals;

                out.push(CodeStmt::If {
                    cond,
                    then_body,
                    elseifs,
                    else_body,
                });
                Ok(next_target)
            }
            NodeKind::While => {
                let cond = self
                    .resolve_optional_input(node, "cond")?
                    .unwrap_or(CodeExpr::Bool(false));
                let next_target = self.next_flow_target(&node.id, "out_next");
                let body_stop = next_target.as_deref().or(stop_node_id);
                let saved_bindings = self.bound_outputs.clone();
                let saved_locals = self.local_defined_vars.clone();
                let body = match self.next_flow_target(&node.id, "out_body") {
                    Some(target) => self.lower_flow_chain(&target, body_stop, macro_ctx)?,
                    None => Vec::new(),
                };
                self.bound_outputs = saved_bindings;
                self.local_defined_vars = saved_locals;
                out.push(CodeStmt::While { cond, body });
                Ok(next_target)
            }
            NodeKind::For { var } => {
                let iter = self
                    .resolve_optional_input(node, "iter")?
                    .unwrap_or(CodeExpr::Range {
                        start: None,
                        stop: Box::new(CodeExpr::Number(0.0)),
                        step: None,
                    });
                let next_target = self.next_flow_target(&node.id, "out_next");
                let body_stop = next_target.as_deref().or(stop_node_id);
                let saved_bindings = self.bound_outputs.clone();
                let saved_locals = self.local_defined_vars.clone();
                self.record_local_var(var);
                let body = match self.next_flow_target(&node.id, "out_body") {
                    Some(target) => self.lower_flow_chain(&target, body_stop, macro_ctx)?,
                    None => Vec::new(),
                };
                self.bound_outputs = saved_bindings;
                self.local_defined_vars = saved_locals;
                out.push(CodeStmt::For {
                    var: var.clone(),
                    iter,
                    body,
                });
                Ok(next_target)
            }
            NodeKind::Break => {
                out.push(CodeStmt::Break);
                Ok(None)
            }
            NodeKind::Return { has_value } => {
                let expr = if *has_value {
                    self.resolve_optional_input(node, "value")?
                } else {
                    None
                };
                out.push(CodeStmt::Return(expr));
                Ok(None)
            }
            NodeKind::Goto {
                thread_expr,
                target_label,
            } => {
                let target_obj = self.resolve_goto_thread(node, thread_expr.as_deref())?;
                let label_expr = match target_label {
                    Some(label) => CodeExpr::string(label),
                    None => self
                        .resolve_optional_input(node, "label")?
                        .unwrap_or_else(|| CodeExpr::string("")),
                };
                let mut args = vec![CallArg::pos(label_expr)];
                self.append_variadic_and_map_args(node, "args", "params", &mut args)?;
                out.push(CodeStmt::ExprStmt(target_obj.method_call("Goto", args)));
                Ok(self.next_flow_target(&node.id, "out_flow"))
            }
            NodeKind::SetVar { target, op } => {
                let value = self
                    .resolve_optional_input(node, "value")?
                    .unwrap_or(CodeExpr::Null);
                let trimmed = target.trim();
                let lvalue = if is_valid_code_ident(trimmed) {
                    self.record_local_var(trimmed);
                    CodeLValue::ident(trimmed)
                } else {
                    CodeLValue::raw(trimmed)
                };
                out.push(CodeStmt::Assign {
                    target: lvalue,
                    op: map_assign_op(*op),
                    value,
                });
                Ok(self.next_flow_target(&node.id, "out_flow"))
            }
            NodeKind::GlobalVar { name, .. } => {
                let expr = self.build_scoped_var_call("Global", name, node)?;
                self.emit_call_with_optional_binding(node, "out_value", expr, out);
                Ok(self.next_flow_target(&node.id, "out_flow"))
            }
            NodeKind::LocalVar { name, .. } => {
                if self.incoming_data_source(&node.id, "value").is_some()
                    || node.params.contains_key("value")
                {
                    self.record_local_var(name);
                }
                let expr = self.build_scoped_var_call("Local", name, node)?;
                self.emit_call_with_optional_binding(node, "out_value", expr, out);
                Ok(self.next_flow_target(&node.id, "out_flow"))
            }
            NodeKind::ApiCall { api_id } => {
                let entry = self.catalog.get(api_id).ok_or_else(|| {
                    FlowError::Validation(format!("unknown ApiCatalog id `{api_id}`"))
                })?;
                let expr = self.lower_api_call_expr(node, entry)?;
                let primary_out = entry
                    .outputs
                    .first()
                    .map_or("out_result", |p| p.id.as_str());
                self.emit_call_with_optional_binding(node, primary_out, expr, out);
                Ok(self.next_flow_target(&node.id, "out_flow"))
            }
            NodeKind::MethodCall {
                object_type,
                method,
            } => {
                let expr =
                    self.lower_method_call_expr(node, object_type.as_deref(), method)?;
                let primary_out = self.primary_method_output_port(object_type.as_deref(), method);
                self.emit_call_with_optional_binding(node, &primary_out, expr, out);
                Ok(self.next_flow_target(&node.id, "out_flow"))
            }
            NodeKind::SpawnThread { target_label } => {
                let label_expr = match target_label {
                    Some(label) => CodeExpr::string(label),
                    None => self
                        .resolve_optional_input(node, "label")?
                        .unwrap_or(CodeExpr::string("")),
                };
                let mut args = vec![CallArg::pos(label_expr)];
                self.append_variadic_and_map_args(node, "args", "params", &mut args)?;
                let expr = CodeExpr::call("CreateThread", args);
                self.emit_call_with_optional_binding(node, "out_thread", expr, out);
                Ok(self.next_flow_target(&node.id, "out_flow"))
            }
            NodeKind::SpawnListener {
                listener_kind,
                target_label,
                event_name,
            } => {
                let label_expr = match target_label {
                    Some(label) => CodeExpr::string(label),
                    None => self
                        .resolve_optional_input(node, "label")?
                        .unwrap_or(CodeExpr::string("")),
                };
                let mut args = vec![CallArg::pos(label_expr)];
                if listener_kind.is_event() {
                    let evt_expr = match event_name {
                        Some(evt) if !evt.trim().is_empty() => CodeExpr::string(evt),
                        _ => self
                            .resolve_optional_input(node, "event_name")?
                            .unwrap_or(CodeExpr::string("")),
                    };
                    args.push(CallArg::pos(evt_expr));
                }
                self.append_variadic_and_map_args(node, "args", "params", &mut args)?;
                let expr = CodeExpr::call(listener_kind.code_name(), args);
                self.emit_call_with_optional_binding(node, "out_listener", expr, out);
                Ok(self.next_flow_target(&node.id, "out_flow"))
            }
            NodeKind::RawCode { lines } => {
                out.push(CodeStmt::RawLines(lines.clone()));
                Ok(self.next_flow_target(&node.id, "out_flow"))
            }
            NodeKind::Macro { macro_id } => {
                let spec = lookup_macro_spec(macro_id).ok_or_else(|| {
                    FlowError::Validation(format!("unknown macro `{macro_id}` on node `{}`", node.id))
                })?;
                let expander = lookup_macro_expander(macro_id).ok_or_else(|| {
                    FlowError::Validation(format!(
                        "no MacroExpander registered for `{macro_id}` on node `{}`",
                        node.id
                    ))
                })?;
                if spec.is_async_continuation && !self.allow_async_macros {
                    return Err(FlowError::Validation(format!(
                        "async continuation macro `{macro_id}` on node `{}` is invalid in this block context",
                        node.id
                    )));
                }

                let primary_arg = self
                    .resolve_optional_input(node, "seconds")?
                    .unwrap_or(CodeExpr::Number(0.0));

                let mut remaining_tails = self.continuation_tails.clone();
                let mut tail_lowerer = BlockLowerer {
                    graph: self.graph,
                    catalog: self.catalog,
                    default_thread_expr: self.default_thread_expr,
                    flow_shared_vars: self.flow_shared_vars,
                    allow_async_macros: self.allow_async_macros,
                    referenced_outputs: self.referenced_outputs.clone(),
                    bound_outputs: self.bound_outputs.clone(),
                    visited_flow: self.visited_flow.clone(),
                    eval_stack: HashSet::new(),
                    local_defined_vars: self.local_defined_vars.clone(),
                    continuation_tails: remaining_tails.clone(),
                    if_depth: 0,
                    terminated_by_async_macro: false,
                    companion_listeners: Vec::new(),
                };

                let mut continuation_body = Vec::new();
                if let Some(next_node_id) = self.next_flow_target(&node.id, "out_flow") {
                    let mut local_tail =
                        tail_lowerer.lower_flow_chain(&next_node_id, stop_node_id, macro_ctx)?;
                    continuation_body.append(&mut local_tail);
                }

                let ended_with_return = continuation_body
                    .last()
                    .is_some_and(|stmt| matches!(stmt, CodeStmt::Return(_)));
                if !ended_with_return && !tail_lowerer.terminated_by_async_macro {
                    while let Some((tail_start_opt, tail_stop_opt)) = remaining_tails.pop() {
                        tail_lowerer.continuation_tails = remaining_tails.clone();
                        if let Some(tail_start) = tail_start_opt {
                            let mut outer_tail = tail_lowerer.lower_flow_chain(
                                &tail_start,
                                tail_stop_opt.as_deref(),
                                macro_ctx,
                            )?;
                            continuation_body.append(&mut outer_tail);
                            if tail_lowerer.terminated_by_async_macro
                                || continuation_body
                                    .last()
                                    .is_some_and(|stmt| matches!(stmt, CodeStmt::Return(_)))
                            {
                                break;
                            }
                        }
                    }
                }

                for companion_lst in tail_lowerer.companion_listeners {
                    continuation_body.push(CodeStmt::Label(companion_lst));
                }

                let mut referenced_in_tail = HashSet::new();
                collect_ident_refs_in_stmts(&continuation_body, &mut referenced_in_tail);
                let passthrough_vars: Vec<String> = self
                    .local_defined_vars
                    .iter()
                    .filter(|v| {
                        !self.flow_shared_vars.contains(v.as_str())
                            && referenced_in_tail.contains(v.as_str())
                    })
                    .cloned()
                    .collect();

                let expanded = expander.expand(
                    macro_ctx,
                    MacroExpansionInput {
                        primary_arg,
                        thread_expr: self.default_thread_expr,
                        continuation_body,
                        passthrough_vars,
                        in_if_branch: self.if_depth > 0,
                    },
                )?;

                out.extend(expanded.inline_stmts);
                self.companion_listeners
                    .extend(expanded.companion_listeners);
                if self.if_depth == 0 {
                    self.terminated_by_async_macro = true;
                }
                Ok(None)
            }
            NodeKind::StateQuery { .. }
            | NodeKind::LiteralOrExpr { .. }
            | NodeKind::Comment { .. }
            | NodeKind::Group { .. } => Ok(None),
        }
    }

    fn emit_call_with_optional_binding(
        &mut self,
        node: &Node,
        primary_output_port: &str,
        expr: CodeExpr,
        out: &mut Vec<CodeStmt>,
    ) {
        let bound_port = self.find_referenced_output_port(node, primary_output_port);
        let var_name = if let Some(explicit) = &node.result_var {
            Some(explicit.clone())
        } else {
            bound_port
                .as_deref()
                .map(|port| sanitize_var_name(&format!("v_{}_{}", node.id, port)))
        };

        if let Some(var) = var_name {
            self.record_local_var(&var);
            let key_port = bound_port.unwrap_or_else(|| primary_output_port.to_string());
            self.bound_outputs
                .insert((node.id.clone(), key_port), var.clone());
            if let Some(explicit) = &node.result_var {
                self.bound_outputs
                    .insert((node.id.clone(), primary_output_port.to_string()), explicit.clone());
            }
            if node.bind_local {
                out.push(CodeStmt::ExprStmt(CodeExpr::call(
                    "Local",
                    vec![
                        CallArg::pos(CodeExpr::string(&var)),
                        CallArg::pos(expr),
                    ],
                )));
            } else {
                out.push(CodeStmt::Assign {
                    target: CodeLValue::ident(&var),
                    op: AstAssignOp::Assign,
                    value: expr,
                });
            }
        } else {
            out.push(CodeStmt::ExprStmt(expr));
        }
    }

    fn find_referenced_output_port(&self, node: &Node, primary_output_port: &str) -> Option<String> {
        if self
            .referenced_outputs
            .contains(&(node.id.clone(), primary_output_port.to_string()))
        {
            return Some(primary_output_port.to_string());
        }
        node.output_ports(self.catalog)
            .into_iter()
            .find(|p| {
                p.port_type.is_data()
                    && self
                        .referenced_outputs
                        .contains(&(node.id.clone(), p.id.clone()))
            })
            .map(|p| p.id)
    }

    fn next_flow_target(&self, node_id: &str, port_id: &str) -> Option<String> {
        self.graph
            .edges
            .iter()
            .find(|e| {
                e.kind == EdgeKind::Flow && e.from.node == node_id && e.from.port == port_id
            })
            .map(|e| e.to.node.clone())
    }

    fn incoming_data_source(&self, node_id: &str, port_id: &str) -> Option<(String, String)> {
        self.graph
            .edges
            .iter()
            .find(|e| e.kind == EdgeKind::Data && e.to.node == node_id && e.to.port == port_id)
            .map(|e| (e.from.node.clone(), e.from.port.clone()))
    }

    fn resolve_optional_input(&mut self, node: &Node, port_id: &str) -> Result<Option<CodeExpr>> {
        if let Some((from_node, from_port)) = self.incoming_data_source(&node.id, port_id) {
            let expr = self.eval_output_expr(&from_node, &from_port)?;
            return Ok(Some(expr));
        }
        if let Some(val) = node.params.get(port_id) {
            return Ok(Some(self.eval_param_value(val)?));
        }
        Ok(None)
    }

    fn resolve_goto_thread(
        &mut self,
        node: &Node,
        thread_expr: Option<&str>,
    ) -> Result<CodeExpr> {
        if let Some(expr) = self.resolve_optional_input(node, "thread")? {
            return Ok(expr);
        }
        match thread_expr.map(str::trim) {
            Some(raw) if !raw.is_empty() => Ok(raw_or_ident(raw)),
            _ => Ok(raw_or_ident(self.default_thread_expr)),
        }
    }

    fn build_scoped_var_call(
        &mut self,
        func: &str,
        var_name: &str,
        node: &Node,
    ) -> Result<CodeExpr> {
        let mut args = vec![CallArg::pos(CodeExpr::string(var_name))];
        if let Some(val_expr) = self.resolve_optional_input(node, "value")? {
            args.push(CallArg::pos(val_expr));
        }
        Ok(CodeExpr::call(func, args))
    }

    fn append_variadic_and_map_args(
        &mut self,
        node: &Node,
        variadic_port: &str,
        map_port: &str,
        args: &mut Vec<CallArg>,
    ) -> Result<()> {
        if let Some((from_node, from_port)) = self.incoming_data_source(&node.id, variadic_port) {
            args.push(CallArg::pos(self.eval_output_expr(&from_node, &from_port)?));
        } else if let Some(val) = node.params.get(variadic_port) {
            self.push_variadic_param_value(val, args)?;
        }

        if let Some(val) = node.params.get(map_port) {
            self.push_expanded_map_value(val, args)?;
        }
        Ok(())
    }

    fn push_variadic_param_value(
        &mut self,
        val: &ParamValue,
        args: &mut Vec<CallArg>,
    ) -> Result<()> {
        match val {
            ParamValue::Null => {}
            ParamValue::List(items) => {
                for item in items {
                    args.push(CallArg::pos(self.eval_param_value(item)?));
                }
            }
            other => {
                args.push(CallArg::pos(self.eval_param_value(other)?));
            }
        }
        Ok(())
    }

    fn push_expanded_map_value(
        &mut self,
        val: &ParamValue,
        args: &mut Vec<CallArg>,
    ) -> Result<()> {
        match val {
            ParamValue::Null => {}
            ParamValue::Map(entries) => {
                for (k, v) in entries {
                    args.push(CallArg::named(k, self.eval_param_value(v)?));
                }
            }
            other => {
                args.push(CallArg::pos(self.eval_param_value(other)?));
            }
        }
        Ok(())
    }

    fn eval_param_value(&mut self, val: &ParamValue) -> Result<CodeExpr> {
        match val {
            ParamValue::Null => Ok(CodeExpr::Null),
            ParamValue::Ref { node, port } => self.eval_output_expr(node, port),
            ParamValue::Var(name) => Ok(CodeExpr::ident(name.trim())),
            ParamValue::Op(expr) => self.eval_param_expr(expr),
            ParamValue::Expr(raw) => Ok(CodeExpr::RawExpr(raw.clone())),
            ParamValue::Literal(lit) => Ok(lower_api_default(lit)),
            ParamValue::List(items) => {
                let mut args = Vec::with_capacity(items.len());
                for item in items {
                    args.push(CallArg::pos(self.eval_param_value(item)?));
                }
                Ok(CodeExpr::CreateList(args))
            }
            ParamValue::Map(entries) => {
                let mut args = Vec::with_capacity(entries.len());
                for (k, v) in entries {
                    args.push(CallArg::named(k, self.eval_param_value(v)?));
                }
                Ok(CodeExpr::CreateList(args))
            }
        }
    }

    fn eval_param_expr(&mut self, expr: &ParamExpr) -> Result<CodeExpr> {
        match expr {
            ParamExpr::Unary { op, operand } => Ok(CodeExpr::unary(
                map_param_unary_op(*op),
                self.eval_param_value(operand)?,
            )),
            ParamExpr::Binary { op, left, right } => Ok(CodeExpr::binary(
                self.eval_param_value(left)?,
                map_param_binary_op(*op),
                self.eval_param_value(right)?,
            )),
            ParamExpr::Member { target, field } => {
                Ok(self.eval_param_value(target)?.member(field.trim()))
            }
            ParamExpr::Index { target, key } => Ok(self
                .eval_param_value(target)?
                .index(self.eval_param_value(key)?)),
        }
    }

    fn eval_output_expr(&mut self, node_id: &str, port_id: &str) -> Result<CodeExpr> {
        if let Some(bound_var) = self
            .bound_outputs
            .get(&(node_id.to_string(), port_id.to_string()))
        {
            return Ok(CodeExpr::ident(bound_var));
        }

        if !self.eval_stack.insert(node_id.to_string()) {
            return Err(FlowError::CycleDetected(vec![node_id.to_string()]));
        }

        let result = self.eval_node_output_inner(node_id, port_id);
        self.eval_stack.remove(node_id);
        result
    }

    fn eval_node_output_inner(&mut self, node_id: &str, port_id: &str) -> Result<CodeExpr> {
        let Some(node) = self.graph.get_node(node_id) else {
            return Err(FlowError::NodeNotFound(node_id.to_string()));
        };

        match &node.kind {
            NodeKind::For { var } if port_id == "out_item" => Ok(CodeExpr::ident(var)),
            NodeKind::GlobalVar { name, is_write } if !*is_write => {
                Ok(CodeExpr::call("Global", vec![CallArg::pos(CodeExpr::string(name))]))
            }
            NodeKind::LocalVar { name, is_write } if !*is_write => {
                Ok(CodeExpr::call("Local", vec![CallArg::pos(CodeExpr::string(name))]))
            }
            NodeKind::StateQuery { query } => Ok(lower_state_query(query)),
            NodeKind::LiteralOrExpr { .. } => match node.params.get("value") {
                Some(val) => self.eval_param_value(val),
                None => Ok(CodeExpr::Null),
            },
            NodeKind::ApiCall { api_id } => {
                let entry = self.catalog.get(api_id).ok_or_else(|| {
                    FlowError::Validation(format!("unknown ApiCatalog id `{api_id}`"))
                })?;
                if entry.entry_kind == ApiEntryKind::GlobalState {
                    return Ok(CodeExpr::ident(&entry.code_name));
                }
                if !entry.is_flow {
                    return self.lower_api_call_expr(node, entry);
                }
                Err(FlowError::Validation(format!(
                    "flow ApiCall `{}` ({}) referenced before execution",
                    node.id, entry.code_name
                )))
            }
            NodeKind::MethodCall {
                object_type,
                method,
            } => {
                let pure_only = object_type.as_deref().is_some_and(|obj| {
                    let matches: Vec<&ApiEntry> = self
                        .catalog
                        .methods_for_object(obj)
                        .into_iter()
                        .filter(|e| e.code_name == *method)
                        .collect();
                    !matches.is_empty() && matches.iter().all(|e| !e.is_flow)
                });
                if pure_only {
                    return self.lower_method_call_expr(node, object_type.as_deref(), method);
                }
                Err(FlowError::Validation(format!(
                    "flow MethodCall `{}` ({method}) referenced before execution",
                    node.id
                )))
            }
            _ => Err(FlowError::Validation(format!(
                "output `{node_id}.{port_id}` is not available as an inline expression"
            ))),
        }
    }

    fn lower_api_call_expr(&mut self, node: &Node, entry: &ApiEntry) -> Result<CodeExpr> {
        if entry.entry_kind == ApiEntryKind::GlobalState {
            return Ok(CodeExpr::ident(&entry.code_name));
        }
        let args = self.collect_entry_args(node, entry)?;
        Ok(build_api_call_expr(&entry.code_name, args))
    }

    fn lower_method_call_expr(
        &mut self,
        node: &Node,
        object_type: Option<&str>,
        method: &str,
    ) -> Result<CodeExpr> {
        let target_expr = if let Some((from_node, from_port)) =
            self.incoming_data_source(&node.id, "target")
        {
            self.eval_output_expr(&from_node, &from_port)?
        } else if let Some(val) = node.params.get("target") {
            match val {
                ParamValue::Expr(raw) => raw_or_ident(raw),
                other => self.eval_param_value(other)?,
            }
        } else {
            CodeExpr::ident(self.default_thread_expr)
        };

        if let Some(obj) = object_type {
            let matches: Vec<&ApiEntry> = self
                .catalog
                .methods_for_object(obj)
                .into_iter()
                .filter(|e| e.code_name == method)
                .collect();
            if let Some(best) = crate::graph::v3::select_best_method_overload(node, self.graph, &matches) {
                let has_extra_non_target_inputs = node.params.keys().any(|k| k != "target")
                    || self.graph.edges.iter().any(|e| {
                        e.kind == EdgeKind::Data && e.to.node == node.id && e.to.port != "target"
                    });
                if best.params.is_empty() && has_extra_non_target_inputs {
                    return Err(FlowError::Validation(format!(
                        "method `{method}` on `{obj}` matched 0-arg overload, but node `{}` received unknown parameters",
                        node.id
                    )));
                }
                let args = self.collect_entry_args(node, best)?;
                return Ok(target_expr.method_call(method, args));
            }
        }

        // 未在 catalog 中匹配到（如 Thread 自定义子标签调用）时按 args + params 发射
        let mut args = Vec::new();
        self.append_variadic_and_map_args(node, "args", "params", &mut args)?;
        Ok(target_expr.method_call(method, args))
    }

    fn primary_method_output_port(&self, object_type: Option<&str>, method: &str) -> String {
        if let Some(obj) = object_type {
            for entry in self.catalog.methods_for_object(obj) {
                if entry.code_name == method
                    && let Some(out) = entry.outputs.first()
                {
                    return out.id.clone();
                }
            }
        }
        "out_result".to_string()
    }

    fn collect_entry_args(&mut self, node: &Node, entry: &ApiEntry) -> Result<Vec<CallArg>> {
        let mut args = Vec::new();
        // 严格按 ApiEntry.params 声明顺序逐项发射，禁止对 Positional / Named 分组重排
        for spec in &entry.params {
            let edge_src = self.incoming_data_source(&node.id, &spec.name);
            let param_val = node.params.get(&spec.name);

            if edge_src.is_none()
                && spec.omit_if_default
                && let Some(ParamValue::Literal(lit)) = param_val
                && spec.default.as_ref() == Some(lit)
            {
                continue;
            }

            match &spec.arg_style {
                ArgStyle::Positional => {
                    if let Some((from_node, from_port)) = edge_src {
                        let expr = self.eval_output_expr(&from_node, &from_port)?;
                        args.push(CallArg::pos(expr));
                    } else if let Some(val) = param_val {
                        args.push(CallArg::pos(self.eval_param_value(val)?));
                    } else if spec.required {
                        let fallback = spec
                            .default
                            .as_ref()
                            .map_or(CodeExpr::Null, lower_api_default);
                        args.push(CallArg::pos(fallback));
                    }
                }
                ArgStyle::Named(code_key) => {
                    if let Some((from_node, from_port)) = edge_src {
                        let expr = self.eval_output_expr(&from_node, &from_port)?;
                        args.push(CallArg::named(code_key, expr));
                    } else if let Some(val) = param_val {
                        args.push(CallArg::named(code_key, self.eval_param_value(val)?));
                    } else if spec.required {
                        let fallback = spec
                            .default
                            .as_ref()
                            .map_or(CodeExpr::Null, lower_api_default);
                        args.push(CallArg::named(code_key, fallback));
                    }
                }
                ArgStyle::VariadicPositional => {
                    if let Some((from_node, from_port)) = edge_src {
                        let expr = self.eval_output_expr(&from_node, &from_port)?;
                        args.push(CallArg::pos(expr));
                    } else if let Some(val) = param_val {
                        self.push_variadic_param_value(val, &mut args)?;
                    }
                }
                ArgStyle::ExpandedNamedMap => {
                    if let Some(val) = param_val {
                        self.push_expanded_map_value(val, &mut args)?;
                    }
                }
            }
        }
        Ok(args)
    }
}

fn collect_param_refs(val: &ParamValue, out: &mut HashSet<(String, String)>) {
    match val {
        ParamValue::Ref { node, port } => {
            out.insert((node.clone(), port.clone()));
        }
        ParamValue::Op(expr) => match expr.as_ref() {
            ParamExpr::Unary { operand, .. } => collect_param_refs(operand, out),
            ParamExpr::Binary { left, right, .. } => {
                collect_param_refs(left, out);
                collect_param_refs(right, out);
            }
            ParamExpr::Member { target, .. } => collect_param_refs(target, out),
            ParamExpr::Index { target, key } => {
                collect_param_refs(target, out);
                collect_param_refs(key, out);
            }
        },
        ParamValue::List(items) => {
            for item in items {
                collect_param_refs(item, out);
            }
        }
        ParamValue::Map(entries) => {
            for (_, v) in entries {
                collect_param_refs(v, out);
            }
        }
        ParamValue::Null | ParamValue::Var(_) | ParamValue::Expr(_) | ParamValue::Literal(_) => {}
    }
}

fn lower_standalone_param_value(val: &ParamValue) -> CodeExpr {
    match val {
        ParamValue::Null | ParamValue::Ref { .. } => CodeExpr::Null,
        ParamValue::Var(name) => CodeExpr::ident(name.trim()),
        ParamValue::Op(expr) => match expr.as_ref() {
            ParamExpr::Unary { op, operand } => CodeExpr::unary(
                map_param_unary_op(*op),
                lower_standalone_param_value(operand),
            ),
            ParamExpr::Binary { op, left, right } => CodeExpr::binary(
                lower_standalone_param_value(left),
                map_param_binary_op(*op),
                lower_standalone_param_value(right),
            ),
            ParamExpr::Member { target, field } => {
                lower_standalone_param_value(target).member(field.trim())
            }
            ParamExpr::Index { target, key } => {
                lower_standalone_param_value(target).index(lower_standalone_param_value(key))
            }
        },
        ParamValue::Expr(raw) => raw_or_ident(raw),
        ParamValue::Literal(lit) => lower_api_default(lit),
        ParamValue::List(items) => CodeExpr::CreateList(
            items
                .iter()
                .map(|i| CallArg::pos(lower_standalone_param_value(i)))
                .collect(),
        ),
        ParamValue::Map(entries) => CodeExpr::CreateList(
            entries
                .iter()
                .map(|(k, v)| CallArg::named(k, lower_standalone_param_value(v)))
                .collect(),
        ),
    }
}

fn map_param_unary_op(op: ParamUnaryOp) -> AstUnaryOp {
    match op {
        ParamUnaryOp::Not => AstUnaryOp::Not,
        ParamUnaryOp::Plus => AstUnaryOp::Plus,
        ParamUnaryOp::Neg => AstUnaryOp::Neg,
    }
}

fn map_param_binary_op(op: ParamBinaryOp) -> AstBinaryOp {
    match op {
        ParamBinaryOp::Pow => AstBinaryOp::Pow,
        ParamBinaryOp::Mul => AstBinaryOp::Mul,
        ParamBinaryOp::Div => AstBinaryOp::Div,
        ParamBinaryOp::FloorDiv => AstBinaryOp::FloorDiv,
        ParamBinaryOp::Mod => AstBinaryOp::Mod,
        ParamBinaryOp::Add => AstBinaryOp::Add,
        ParamBinaryOp::Sub => AstBinaryOp::Sub,
        ParamBinaryOp::In => AstBinaryOp::In,
        ParamBinaryOp::Lt => AstBinaryOp::Lt,
        ParamBinaryOp::Le => AstBinaryOp::Le,
        ParamBinaryOp::Gt => AstBinaryOp::Gt,
        ParamBinaryOp::Ge => AstBinaryOp::Ge,
        ParamBinaryOp::Eq => AstBinaryOp::Eq,
        ParamBinaryOp::Ne => AstBinaryOp::Ne,
        ParamBinaryOp::And => AstBinaryOp::And,
        ParamBinaryOp::Xor => AstBinaryOp::Xor,
        ParamBinaryOp::Or => AstBinaryOp::Or,
        ParamBinaryOp::ShortAnd => AstBinaryOp::ShortAnd,
        ParamBinaryOp::ShortOr => AstBinaryOp::ShortOr,
    }
}

fn lower_api_default(lit: &ApiDefaultValue) -> CodeExpr {
    match lit {
        ApiDefaultValue::Null => CodeExpr::Null,
        ApiDefaultValue::Bool(b) => CodeExpr::Bool(*b),
        ApiDefaultValue::Number(n) => CodeExpr::Number(*n),
        ApiDefaultValue::String(s) => CodeExpr::String(s.clone()),
        ApiDefaultValue::Vec3([x, y, z]) => CodeExpr::Vector {
            x: Box::new(CodeExpr::Number(*x)),
            y: Box::new(CodeExpr::Number(*y)),
            z: Some(Box::new(CodeExpr::Number(*z))),
        },
        ApiDefaultValue::Quat([rx, ry, rz, rw]) => CodeExpr::Quaternion {
            rx: Box::new(CodeExpr::Number(*rx)),
            ry: Box::new(CodeExpr::Number(*ry)),
            rz: Box::new(CodeExpr::Number(*rz)),
            rw: Box::new(CodeExpr::Number(*rw)),
        },
        ApiDefaultValue::Color([r, g, b, a]) => CodeExpr::Color {
            r: Box::new(CodeExpr::Number(*r)),
            g: Box::new(CodeExpr::Number(*g)),
            b: Box::new(CodeExpr::Number(*b)),
            a: Some(Box::new(CodeExpr::Number(*a))),
        },
    }
}

fn build_api_call_expr(code_name: &str, args: Vec<CallArg>) -> CodeExpr {
    let all_positional = args.iter().all(|a| matches!(a, CallArg::Positional(_)));
    if code_name == "CreateList" {
        return CodeExpr::CreateList(args);
    }
    if all_positional {
        let mut pos_exprs: Vec<CodeExpr> = args
            .iter()
            .filter_map(|a| match a {
                CallArg::Positional(e) => Some(e.clone()),
                CallArg::Named(..) => None,
            })
            .collect();
        match (code_name, pos_exprs.len()) {
            ("Vector", 2) => {
                let y = pos_exprs.remove(1);
                let x = pos_exprs.remove(0);
                return CodeExpr::Vector {
                    x: Box::new(x),
                    y: Box::new(y),
                    z: None,
                };
            }
            ("Vector", 3) => {
                let z = pos_exprs.remove(2);
                let y = pos_exprs.remove(1);
                let x = pos_exprs.remove(0);
                return CodeExpr::Vector {
                    x: Box::new(x),
                    y: Box::new(y),
                    z: Some(Box::new(z)),
                };
            }
            ("Quaternion", 4) => {
                let rw = pos_exprs.remove(3);
                let rz = pos_exprs.remove(2);
                let ry = pos_exprs.remove(1);
                let rx = pos_exprs.remove(0);
                return CodeExpr::Quaternion {
                    rx: Box::new(rx),
                    ry: Box::new(ry),
                    rz: Box::new(rz),
                    rw: Box::new(rw),
                };
            }
            ("Color", 3) => {
                let b = pos_exprs.remove(2);
                let g = pos_exprs.remove(1);
                let r = pos_exprs.remove(0);
                return CodeExpr::Color {
                    r: Box::new(r),
                    g: Box::new(g),
                    b: Box::new(b),
                    a: None,
                };
            }
            ("Color", 4) => {
                let a = pos_exprs.remove(3);
                let b = pos_exprs.remove(2);
                let g = pos_exprs.remove(1);
                let r = pos_exprs.remove(0);
                return CodeExpr::Color {
                    r: Box::new(r),
                    g: Box::new(g),
                    b: Box::new(b),
                    a: Some(Box::new(a)),
                };
            }
            ("Range", 1) => {
                let stop = pos_exprs.remove(0);
                return CodeExpr::Range {
                    start: None,
                    stop: Box::new(stop),
                    step: None,
                };
            }
            ("Range", 2) => {
                let stop = pos_exprs.remove(1);
                let start = pos_exprs.remove(0);
                return CodeExpr::Range {
                    start: Some(Box::new(start)),
                    stop: Box::new(stop),
                    step: None,
                };
            }
            ("Range", 3) => {
                let step = pos_exprs.remove(2);
                let stop = pos_exprs.remove(1);
                let start = pos_exprs.remove(0);
                return CodeExpr::Range {
                    start: Some(Box::new(start)),
                    stop: Box::new(stop),
                    step: Some(Box::new(step)),
                };
            }
            _ => {}
        }
    }
    CodeExpr::call(code_name, args)
}

fn lower_state_query(query: &StateQueryKind) -> CodeExpr {
    use super::ast::BinaryOp;

    match query {
        StateQueryKind::StatePath { path } => {
            let trimmed = path.trim();
            if trimmed.is_empty() {
                return CodeExpr::ident("_state");
            }
            let segments: Vec<&str> = trimmed.split('.').collect();
            if segments.iter().all(|s| is_valid_code_ident(s)) {
                let mut expr = CodeExpr::ident("_state");
                for seg in segments {
                    expr = expr.member(seg);
                }
                expr
            } else {
                CodeExpr::RawExpr(format!("_state.{trimmed}"))
            }
        }
        StateQueryKind::CheckCosplay { cosplay_id, mode } => {
            let lookup = CodeExpr::ident("_state")
                .member("Cosplay")
                .index(CodeExpr::string(cosplay_id));
            match mode {
                CosplayCheckMode::Wearing => {
                    CodeExpr::binary(lookup, BinaryOp::Eq, CodeExpr::Bool(true))
                }
                CosplayCheckMode::Owned => CodeExpr::binary(lookup, BinaryOp::Ne, CodeExpr::Null),
            }
        }
        StateQueryKind::CheckAdultToy { toy, equipped_only } => {
            let lookup = if is_valid_code_ident(toy) {
                CodeExpr::ident("_state").member("AdultToys").member(toy)
            } else {
                CodeExpr::ident("_state")
                    .member("AdultToys")
                    .index(CodeExpr::string(toy))
            };
            if *equipped_only {
                CodeExpr::binary(lookup, BinaryOp::Eq, CodeExpr::Bool(true))
            } else {
                CodeExpr::binary(lookup, BinaryOp::Ne, CodeExpr::Null)
            }
        }
        StateQueryKind::CheckHandcuffs { check_type } => {
            let handcuffs = CodeExpr::ident("_state").member("Handcuffs");
            match check_type {
                None => handcuffs.member("State"),
                Some(t) => CodeExpr::binary(handcuffs.member("Type"), BinaryOp::Eq, CodeExpr::string(t)),
            }
        }
    }
}

fn map_assign_op(op: GraphAssignOp) -> AstAssignOp {
    match op {
        GraphAssignOp::Assign => AstAssignOp::Assign,
        GraphAssignOp::AddAssign => AstAssignOp::AddAssign,
        GraphAssignOp::SubAssign => AstAssignOp::SubAssign,
        GraphAssignOp::MulAssign => AstAssignOp::MulAssign,
        GraphAssignOp::DivAssign => AstAssignOp::DivAssign,
    }
}

fn raw_or_ident(raw: &str) -> CodeExpr {
    let trimmed = raw.trim();
    if is_valid_code_ident(trimmed) {
        CodeExpr::ident(trimmed)
    } else {
        CodeExpr::RawExpr(trimmed.to_string())
    }
}

fn sanitize_var_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 2);
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() || out.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    if !is_valid_code_ident(&out) {
        out.insert_str(0, "v_");
    }
    out
}

fn is_builtin_reserved_var(ident: &str) -> bool {
    matches!(
        ident,
        "_state"
            | "_this"
            | "_args"
            | "_timediff"
            | "_time"
            | "_stagechanged"
            | "_save"
            | "_settings"
            | "_mod"
            | "_mods"
            | "_name"
            | "_result"
            | "_eventdata"
            | "_eventname"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::v3::{
        Edge, FunctionBlock, PhaseBlock, PortType, SharedVarDecl, SpawnListenerKind, Vec2,
    };

    #[test]
    fn test_lower_init_functions_and_standalone_listeners() {
        let catalog = ApiCatalog::global();
        let mut init = BlockGraph::new();
        let mut n_global = Node::new(
            "g1",
            NodeKind::GlobalVar {
                name: "score".to_string(),
                is_write: true,
            },
        );
        n_global
            .params
            .insert("value".to_string(), ParamValue::number(0.0));
        let _ = init.add_node(n_global);

        let mut fn_body = BlockGraph::new();
        let mut n_ret = Node::new("r1", NodeKind::Return { has_value: true });
        n_ret
            .params
            .insert("value".to_string(), ParamValue::expr("_args[0] + _args[1]"));
        let _ = fn_body.add_node(n_ret);

        let mut lst_body = BlockGraph::new();
        let mut n_log = Node::new(
            "l1",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        n_log
            .params
            .insert("output".to_string(), ParamValue::expr("_eventdata"));
        let _ = lst_body.add_node(n_log);

        let module = MissionModule {
            id: "mod_common".to_string(),
            name: "common".to_string(),
            init,
            flows: vec![],
            functions: vec![FunctionBlock {
                id: "fn_add".to_string(),
                name: "add_two".to_string(),
                params: vec![],
                body: fn_body,
            }],
            listeners: vec![ListenerBlock {
                id: "lst_evt".to_string(),
                name: "on_ping".to_string(),
                kind: SpawnListenerKind::EventListener,
                event_name: Some("ping".to_string()),
                auto_spawn: true,
                var_name: Some("ping_listener".to_string()),
                params: vec![],
                body: lst_body,
            }],
        };

        let Ok(code) = compile_module(&module, catalog) else {
            panic!("compile_module failed");
        };
        let expected = "\
Global(\"score\", 0)
ping_listener = CreateEventListener(\"on_ping\", \"ping\")

add_two:
\treturn _args[0] + _args[1]

on_ping:
\tLog(_eventdata)
";
        assert_eq!(code, expected);
        assert!(!code.contains("CreateThread(\"add_two\")"));
        assert!(!code.contains("thread = _this"));
        assert!(!code.contains("_result = null"));
    }

    #[test]
    fn test_lower_mission_flow_shared_vars_nested_phases_and_auto_goto() {
        let catalog = ApiCatalog::global();

        let mut cp1_body = BlockGraph::new();
        let mut n_spawn = Node::new(
            "sp1",
            NodeKind::SpawnListener {
                listener_kind: SpawnListenerKind::LocalListener,
                target_label: Some("wait_tick".to_string()),
                event_name: None,
            },
        );
        n_spawn.result_var = Some("tick_lst".to_string());
        n_spawn.params.insert(
            "params".to_string(),
            ParamValue::Map(vec![("waittime".to_string(), ParamValue::number(5.0))]),
        );
        let _ = cp1_body.add_node(n_spawn);

        let mut tick_body = BlockGraph::new();
        let mut n_goto = Node::new(
            "gt2",
            NodeKind::Goto {
                thread_expr: None,
                target_label: Some("cp2".to_string()),
            },
        );
        n_goto.params.insert(
            "params".to_string(),
            ParamValue::Map(vec![("from".to_string(), ParamValue::string("cp1"))]),
        );
        let _ = tick_body.add_node(n_goto);

        let module = MissionModule {
            id: "mod_main".to_string(),
            name: "main".to_string(),
            init: BlockGraph::new(),
            flows: vec![MissionFlow {
                id: "flow_m".to_string(),
                name: "mission_main".to_string(),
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
                        id: "p1".to_string(),
                        name: "cp1".to_string(),
                        params: vec![],
                        body: cp1_body,
                        local_listeners: vec![ListenerBlock {
                            id: "l_wait".to_string(),
                            name: "wait_tick".to_string(),
                            kind: SpawnListenerKind::LocalListener,
                            event_name: None,
                            auto_spawn: false,
                            var_name: None,
                            params: vec![],
                            body: tick_body,
                        }],
                        local_functions: vec![],
                    },
                    PhaseBlock {
                        id: "p2".to_string(),
                        name: "cp2".to_string(),
                        params: vec![],
                        body: BlockGraph::new(),
                        local_listeners: vec![],
                        local_functions: vec![],
                    },
                ],
            }],
            functions: vec![],
            listeners: vec![],
        };

        let Ok(code) = compile_module(&module, catalog) else {
            panic!("compile_module failed");
        };
        let expected = "\
main_thread = CreateThread(\"mission_main\")

mission_main:
\tLocal(\"thread\", _this)
\tLocal(\"counter\", 0)
\tthread.Goto(\"cp1\")
\tcp1:
\t\ttick_lst = CreateListenerLocal(\"wait_tick\", waittime=5)
\t\twait_tick:
\t\t\tthread.Goto(\"cp2\", from=\"cp1\")
\tcp2:
";
        assert_eq!(code, expected);
    }

    #[test]
    fn test_lower_control_flow_if_out_next_while_for_break_return_goto() {
        let catalog = ApiCatalog::global();
        let mut g = BlockGraph::new();

        let mut n_if = Node::new("n_if", NodeKind::If { elseif_count: 1 });
        n_if.params
            .insert("cond".to_string(), ParamValue::expr("x == 0"));
        n_if.params
            .insert("elseif_cond_0".to_string(), ParamValue::expr("x < 0"));

        let mut n_log_t = Node::new(
            "n_lt",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        n_log_t
            .params
            .insert("output".to_string(), ParamValue::string("zero"));

        let mut n_ret_ei = Node::new("n_ei", NodeKind::Return { has_value: true });
        n_ret_ei
            .params
            .insert("value".to_string(), ParamValue::number(-1.0));

        let mut n_set_f = Node::new(
            "n_sf",
            NodeKind::SetVar {
                target: "list.arg1".to_string(),
                op: GraphAssignOp::AddAssign,
            },
        );
        n_set_f
            .params
            .insert("value".to_string(), ParamValue::number(2.0));

        let mut n_range = Node::new(
            "n_rng",
            NodeKind::ApiCall {
                api_id: "range_start_stop".to_string(),
            },
        );
        n_range
            .params
            .insert("start".to_string(), ParamValue::number(0.0));
        n_range
            .params
            .insert("stop".to_string(), ParamValue::number(5.0));

        let n_for = Node::new(
            "n_for",
            NodeKind::For {
                var: "idx".to_string(),
            },
        );

        let n_log_idx = Node::new(
            "n_li",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        let n_brk = Node::new("n_brk", NodeKind::Break);

        let mut n_while = Node::new("n_wh", NodeKind::While);
        n_while
            .params
            .insert("cond".to_string(), ParamValue::bool(false));

        let mut n_goto = Node::new(
            "n_gt",
            NodeKind::Goto {
                thread_expr: None,
                target_label: Some("done".to_string()),
            },
        );
        n_goto.position = Vec2::new(100.0, 0.0);

        let mut n_after_goto = Node::new(
            "n_ag",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        n_after_goto
            .params
            .insert("output".to_string(), ParamValue::string("still runs"));

        for n in [
            n_if,
            n_log_t,
            n_ret_ei,
            n_set_f,
            n_range,
            n_for,
            n_log_idx,
            n_brk,
            n_while,
            n_goto,
            n_after_goto,
        ] {
            let _ = g.add_node(n);
        }

        let _ = g.add_edge(Edge::flow("e1", "n_if", "out_true", "n_lt", "in_flow"));
        let _ = g.add_edge(Edge::flow("e2", "n_if", "elseif_0", "n_ei", "in_flow"));
        let _ = g.add_edge(Edge::flow("e3", "n_if", "out_false", "n_sf", "in_flow"));
        let _ = g.add_edge(Edge::flow("e4", "n_if", "out_next", "n_for", "in_flow"));
        let _ = g.add_edge(Edge::data("ed1", "n_rng", "out_list", "n_for", "iter"));
        let _ = g.add_edge(Edge::flow("e5", "n_for", "out_body", "n_li", "in_flow"));
        let _ = g.add_edge(Edge::data("ed2", "n_for", "out_item", "n_li", "output"));
        let _ = g.add_edge(Edge::flow("e6", "n_li", "out_flow", "n_brk", "in_flow"));
        let _ = g.add_edge(Edge::flow("e7", "n_for", "out_next", "n_wh", "in_flow"));
        let _ = g.add_edge(Edge::flow("e8", "n_wh", "out_next", "n_gt", "in_flow"));
        let _ = g.add_edge(Edge::flow("e9", "n_gt", "out_flow", "n_ag", "in_flow"));

        let module = MissionModule {
            id: "mod_cf".to_string(),
            name: "cf".to_string(),
            init: g,
            flows: vec![],
            functions: vec![FunctionBlock {
                id: "f_done".to_string(),
                name: "done".to_string(),
                params: vec![],
                body: BlockGraph::new(),
            }],
            listeners: vec![],
        };

        let Ok(code) = compile_module(&module, catalog) else {
            panic!("compile_module failed");
        };
        let expected = "\
if x == 0
\tLog(\"zero\")
elseif x < 0
\treturn (-1)
else
\tlist.arg1 += 2
for idx in Range(0, 5)
\tLog(idx)
\tbreak
while false
_this.Goto(\"done\")
Log(\"still runs\")

done:
";
        assert_eq!(code, expected);
    }

    #[test]
    fn test_lower_declarative_api_calls_and_omit_default() {
        let catalog = ApiCatalog::global();
        let mut g = BlockGraph::new();

        // 1. OwnCosplay: Named("owns") 在前 + VariadicPositional 在后
        let mut n_own = Node::new(
            "n1",
            NodeKind::ApiCall {
                api_id: "own_cosplay".to_string(),
            },
        );
        n_own.params.insert("owns".to_string(), ParamValue::bool(true));
        n_own
            .params
            .insert("cosplay_key".to_string(), ParamValue::string("Maid"));
        n_own.params.insert(
            "more_cosplays".to_string(),
            ParamValue::List(vec![ParamValue::string("Nurse")]),
        );

        // 2. CreateArea (compass=true 默认省略)
        let mut n_area = Node::new(
            "n2",
            NodeKind::ApiCall {
                api_id: "create_area_sphere".to_string(),
            },
        );
        n_area.result_var = Some("area".to_string());
        n_area
            .params
            .insert("type".to_string(), ParamValue::string("sphere"));
        n_area
            .params
            .insert("stage".to_string(), ParamValue::string("Residence"));
        n_area.params.insert("x".to_string(), ParamValue::number(-26.6));
        n_area.params.insert("y".to_string(), ParamValue::number(-0.1));
        n_area.params.insert("z".to_string(), ParamValue::number(-120.0));
        n_area.params.insert("r".to_string(), ParamValue::number(1.6));
        n_area
            .params
            .insert("compass".to_string(), ParamValue::bool(true));

        // 3. CreateGallery 跳过前置可选位置参数，只传 area（不得补 null）
        let mut n_gal = Node::new(
            "n3",
            NodeKind::ApiCall {
                api_id: "create_gallery".to_string(),
            },
        );
        n_gal.result_var = Some("gal".to_string());

        // 4. GlobalState (_timediff) 与纯数学 (Sin) 内联
        let n_dt = Node::new(
            "n_dt",
            NodeKind::ApiCall {
                api_id: "global_timediff".to_string(),
            },
        );
        let mut n_sin = Node::new(
            "n_sin",
            NodeKind::ApiCall {
                api_id: "sin".to_string(),
            },
        );
        n_sin
            .params
            .insert("angle".to_string(), ParamValue::ref_port("n_dt", "out_value"));
        let n_log = Node::new(
            "n4",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );

        for n in [n_own, n_area, n_gal, n_dt, n_sin, n_log] {
            let _ = g.add_node(n);
        }
        let _ = g.add_edge(Edge::flow("f1", "n1", "out_flow", "n2", "in_flow"));
        let _ = g.add_edge(Edge::flow("f2", "n2", "out_flow", "n3", "in_flow"));
        let _ = g.add_edge(Edge::data("d1", "n2", "out_area", "n3", "area"));
        let _ = g.add_edge(Edge::flow("f3", "n3", "out_flow", "n4", "in_flow"));
        let _ = g.add_edge(Edge::data("d2", "n_sin", "out_value", "n4", "output"));

        let module = MissionModule {
            id: "mod_api".to_string(),
            name: "api".to_string(),
            init: g,
            flows: vec![],
            functions: vec![],
            listeners: vec![],
        };

        let Ok(code) = compile_module(&module, catalog) else {
            panic!("compile_module failed");
        };
        let expected = "\
OwnCosplay(owns=true, \"Maid\", \"Nurse\")
area = CreateArea(type=\"sphere\", stage=\"Residence\", x=(-26.6), y=(-0.1), z=(-120), r=1.6)
gal = CreateGallery(area)
Log(Sin(_timediff))
";
        assert_eq!(code, expected);
    }

    #[test]
    fn test_lower_method_call_overload_disambiguation_and_thread_sublabel() {
        let catalog = ApiCatalog::global();
        let mut g = BlockGraph::new();

        // 1. MessengerChat.Add 位置+命名混排
        let mut n_chat = Node::new(
            "n1",
            NodeKind::MethodCall {
                object_type: Some("MessengerChat".to_string()),
                method: "Add".to_string(),
            },
        );
        n_chat
            .params
            .insert("target".to_string(), ParamValue::expr("chat"));
        n_chat
            .params
            .insert("text".to_string(), ParamValue::string("hi"));
        n_chat
            .params
            .insert("orientation".to_string(), ParamValue::string("Left"));
        n_chat
            .params
            .insert("user".to_string(), ParamValue::string("Dev"));
        n_chat
            .params
            .insert("silent".to_string(), ParamValue::bool(true));

        // 2. Area.Inside 无参 vs 坐标重载消歧
        let mut n_inside_0 = Node::new(
            "n_in0",
            NodeKind::MethodCall {
                object_type: Some("Area".to_string()),
                method: "Inside".to_string(),
            },
        );
        n_inside_0
            .params
            .insert("target".to_string(), ParamValue::expr("area"));

        let n_if = Node::new("n_if", NodeKind::If { elseif_count: 0 });

        // 3. Thread 自定义子标签调用
        let mut n_sub = Node::new(
            "n_sub",
            NodeKind::MethodCall {
                object_type: Some("Thread".to_string()),
                method: "CustomMethod".to_string(),
            },
        );
        n_sub
            .params
            .insert("target".to_string(), ParamValue::expr("helper_thread"));
        n_sub
            .params
            .insert("args".to_string(), ParamValue::List(vec![ParamValue::number(10.0)]));
        n_sub.params.insert(
            "params".to_string(),
            ParamValue::Map(vec![("flag".to_string(), ParamValue::bool(true))]),
        );

        for n in [n_chat, n_inside_0, n_if, n_sub] {
            let _ = g.add_node(n);
        }
        let _ = g.add_edge(Edge::flow("f1", "n1", "out_flow", "n_if", "in_flow"));
        let _ = g.add_edge(Edge::data("d1", "n_in0", "out_inside", "n_if", "cond"));
        let _ = g.add_edge(Edge::flow("f2", "n_if", "out_true", "n_sub", "in_flow"));

        let module = MissionModule {
            id: "mod_m".to_string(),
            name: "m".to_string(),
            init: g,
            flows: vec![],
            functions: vec![],
            listeners: vec![],
        };

        let Ok(code) = compile_module(&module, catalog) else {
            panic!("compile_module failed");
        };
        let expected = "\
chat.Add(\"hi\", \"Left\", user=\"Dev\", silent=true)
if area.Inside()
\thelper_thread.CustomMethod(10, flag=true)
";
        assert_eq!(code, expected);
    }

    #[test]
    fn test_lower_state_queries_and_raw_escape_hatches() {
        let catalog = ApiCatalog::global();
        let mut g = BlockGraph::new();

        let n_cos = Node::new(
            "q_cos",
            NodeKind::StateQuery {
                query: StateQueryKind::CheckCosplay {
                    cosplay_id: "Maid".to_string(),
                    mode: CosplayCheckMode::Wearing,
                },
            },
        );
        let n_toy = Node::new(
            "q_toy",
            NodeKind::StateQuery {
                query: StateQueryKind::CheckAdultToy {
                    toy: "PistonFuta".to_string(),
                    equipped_only: true,
                },
            },
        );
        let n_hc = Node::new(
            "q_hc",
            NodeKind::StateQuery {
                query: StateQueryKind::CheckHandcuffs {
                    check_type: Some("KeyHandcuff".to_string()),
                },
            },
        );
        let mut n_lit = Node::new(
            "q_lit",
            NodeKind::LiteralOrExpr {
                value_type: PortType::Boolean,
            },
        );
        n_lit
            .params
            .insert("value".to_string(), ParamValue::expr("_state.DayTime && !false"));

        let n_if = Node::new("n_if", NodeKind::If { elseif_count: 2 });
        let n_raw = Node::new(
            "n_raw",
            NodeKind::RawCode {
                lines: vec!["# raw block\nLog(\"ok\")".to_string()],
            },
        );
        let n_log_toy = Node::new(
            "n_l1",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        let n_log_hc = Node::new(
            "n_l2",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );

        for n in [n_cos, n_toy, n_hc, n_lit, n_if, n_raw, n_log_toy, n_log_hc] {
            let _ = g.add_node(n);
        }
        let _ = g.add_edge(Edge::data("d1", "q_cos", "out_value", "n_if", "cond"));
        let _ = g.add_edge(Edge::data("d2", "q_lit", "out_value", "n_if", "elseif_cond_0"));
        let _ = g.add_edge(Edge::data("d3", "q_toy", "out_value", "n_if", "elseif_cond_1"));
        let _ = g.add_edge(Edge::flow("f1", "n_if", "out_true", "n_raw", "in_flow"));
        let _ = g.add_edge(Edge::flow("f2", "n_if", "elseif_0", "n_l1", "in_flow"));
        let _ = g.add_edge(Edge::data("d4", "q_hc", "out_value", "n_l1", "output"));
        let _ = g.add_edge(Edge::flow("f3", "n_if", "out_false", "n_l2", "in_flow"));
        let _ = g.add_edge(Edge::data("d5", "q_toy", "out_value", "n_l2", "output"));

        let module = MissionModule {
            id: "mod_q".to_string(),
            name: "q".to_string(),
            init: g,
            flows: vec![],
            functions: vec![],
            listeners: vec![],
        };

        let Ok(code) = compile_module(&module, catalog) else {
            panic!("compile_module failed");
        };
        let expected = "\
if _state.Cosplay[\"Maid\"] == true
\t# raw block
\tLog(\"ok\")
elseif _state.DayTime && !false
\tLog(_state.Handcuffs.Type == \"KeyHandcuff\")
elseif _state.AdultToys.PistonFuta == true
else
\tLog(_state.AdultToys.PistonFuta == true)
";
        assert_eq!(code, expected);
    }

    #[test]
    fn test_compile_module_validation_and_cross_file_symbols() {
        let catalog = ApiCatalog::global();
        let mut init = BlockGraph::new();
        let _ = init.add_node(Node::new(
            "gt",
            NodeKind::Goto {
                thread_expr: None,
                target_label: Some("remote_entry".to_string()),
            },
        ));
        let mod_a = MissionModule {
            id: "mod_a".to_string(),
            name: "a".to_string(),
            init,
            flows: vec![],
            functions: vec![],
            listeners: vec![],
        };

        // 缺少符号表时应因未解析标签而报错
        assert!(compile_module(&mod_a, catalog).is_err());

        // 传入含 remote_entry 的跨文件符号表后编译通过
        let mod_b = MissionModule {
            id: "mod_b".to_string(),
            name: "b".to_string(),
            init: BlockGraph::new(),
            flows: vec![],
            functions: vec![FunctionBlock {
                id: "fn_r".to_string(),
                name: "remote_entry".to_string(),
                params: vec![],
                body: BlockGraph::new(),
            }],
            listeners: vec![],
        };
        let (symbols, issues) = ProjectSymbolTable::from_modules(&[&mod_a, &mod_b]);
        assert!(issues.is_empty());

        let Ok(code) = compile_module_with_symbols(&mod_a, catalog, &symbols) else {
            panic!("compile_module_with_symbols failed");
        };
        assert_eq!(code, "_this.Goto(\"remote_entry\")\n");
    }

    #[test]
    fn test_compile_full_testmission_like_flow_snapshot() {
        let catalog = ApiCatalog::global();

        // reset local listener: if _stagechanged & _state.Position.stage == "Apart" { thread.Goto("cp1") }
        let mut reset_body = BlockGraph::new();
        let n_sc = Node::new(
            "n_sc",
            NodeKind::ApiCall {
                api_id: "global_stagechanged".to_string(),
            },
        );
        let n_st = Node::new(
            "n_st",
            NodeKind::StateQuery {
                query: StateQueryKind::StatePath {
                    path: "Position.stage".to_string(),
                },
            },
        );
        let mut n_if = Node::new("n_if", NodeKind::If { elseif_count: 0 });
        n_if.params.insert(
            "cond".to_string(),
            ParamValue::expr("_stagechanged & _state.Position.stage == \"Apart\""),
        );
        let n_reset_goto = Node::new(
            "n_rg",
            NodeKind::Goto {
                thread_expr: None,
                target_label: Some("cp1".to_string()),
            },
        );
        for n in [n_sc, n_st, n_if, n_reset_goto] {
            let _ = reset_body.add_node(n);
        }
        let _ = reset_body.add_edge(Edge::flow("ef_r", "n_if", "out_true", "n_rg", "in_flow"));

        // cp1: CreateArea -> CreateZone -> missionpanel.SetVisible(true) -> CreateCondition -> CreateListenerLocal
        let mut cp1_body = BlockGraph::new();
        let mut n_area = Node::new(
            "n_area",
            NodeKind::ApiCall {
                api_id: "create_area_sphere".to_string(),
            },
        );
        n_area.result_var = Some("area".to_string());
        n_area
            .params
            .insert("type".to_string(), ParamValue::string("sphere"));
        n_area
            .params
            .insert("stage".to_string(), ParamValue::string("Residence"));
        n_area.params.insert("x".to_string(), ParamValue::number(-26.6));
        n_area.params.insert("y".to_string(), ParamValue::number(-0.1));
        n_area
            .params
            .insert("z".to_string(), ParamValue::number(-120.0));
        n_area.params.insert("r".to_string(), ParamValue::number(1.6));
        n_area
            .params
            .insert("compass".to_string(), ParamValue::bool(false));

        let mut n_zone = Node::new(
            "n_zone",
            NodeKind::ApiCall {
                api_id: "create_zone".to_string(),
            },
        );
        n_zone.result_var = Some("zone".to_string());

        let mut n_panel_vis = Node::new(
            "n_pv",
            NodeKind::MethodCall {
                object_type: Some("MissionPanel".to_string()),
                method: "SetVisible".to_string(),
            },
        );
        n_panel_vis
            .params
            .insert("target".to_string(), ParamValue::expr("missionpanel"));
        n_panel_vis
            .params
            .insert("visible".to_string(), ParamValue::bool(true));

        let mut n_cond = Node::new(
            "n_cond",
            NodeKind::ApiCall {
                api_id: "create_condition".to_string(),
            },
        );
        n_cond.result_var = Some("condition".to_string());
        n_cond.params.insert(
            "condition".to_string(),
            ParamValue::string("[Exposed_Front,Exposed_Hip,!Exposed_All]"),
        );

        let mut n_lst = Node::new(
            "n_lst",
            NodeKind::SpawnListener {
                listener_kind: SpawnListenerKind::LocalListener,
                target_label: Some("generic_listener".to_string()),
                event_name: None,
            },
        );
        n_lst.result_var = Some("listener".to_string());
        n_lst.params.insert(
            "params".to_string(),
            ParamValue::Map(vec![
                ("nextcheckpoint".to_string(), ParamValue::string("cp2")),
                ("maxduration".to_string(), ParamValue::number(5.0)),
                ("panelmode".to_string(), ParamValue::number(2.0)),
            ]),
        );

        for n in [n_area, n_zone, n_panel_vis, n_cond, n_lst] {
            let _ = cp1_body.add_node(n);
        }
        let _ = cp1_body.add_edge(Edge::flow("f1", "n_area", "out_flow", "n_zone", "in_flow"));
        let _ = cp1_body.add_edge(Edge::data("d1", "n_area", "out_area", "n_zone", "areas"));
        let _ = cp1_body.add_edge(Edge::flow("f2", "n_zone", "out_flow", "n_pv", "in_flow"));
        let _ = cp1_body.add_edge(Edge::flow("f3", "n_pv", "out_flow", "n_cond", "in_flow"));
        let _ = cp1_body.add_edge(Edge::flow("f4", "n_cond", "out_flow", "n_lst", "in_flow"));

        // cp2: DropItem -> SetVar(lastzone = null)
        let mut cp2_body = BlockGraph::new();
        let mut n_drop = Node::new(
            "n_drop",
            NodeKind::ApiCall {
                api_id: "drop_item".to_string(),
            },
        );
        n_drop
            .params
            .insert("itemtype".to_string(), ParamValue::string("Coat"));
        n_drop
            .params
            .insert("stage".to_string(), ParamValue::string("Residence"));
        n_drop.params.insert("x".to_string(), ParamValue::number(-26.6));
        n_drop.params.insert("y".to_string(), ParamValue::number(-0.1));
        n_drop
            .params
            .insert("z".to_string(), ParamValue::number(-120.0));

        let mut n_clear_zone = Node::new(
            "n_cz",
            NodeKind::SetVar {
                target: "lastzone".to_string(),
                op: GraphAssignOp::Assign,
            },
        );
        n_clear_zone
            .params
            .insert("value".to_string(), ParamValue::Null);

        let _ = cp2_body.add_node(n_drop);
        let _ = cp2_body.add_node(n_clear_zone);
        let _ = cp2_body.add_edge(Edge::flow("fc1", "n_drop", "out_flow", "n_cz", "in_flow"));

        let module = MissionModule {
            id: "mod_tm".to_string(),
            name: "testmission".to_string(),
            init: BlockGraph::new(),
            flows: vec![MissionFlow {
                id: "flow_tm".to_string(),
                name: "testmission".to_string(),
                var_name: "testmission".to_string(),
                auto_start: true,
                shared_vars: vec![SharedVarDecl {
                    name: "missionpanel".to_string(),
                    init: ParamValue::expr("CreateMissionPanel()"),
                }],
                init_body: BlockGraph::new(),
                local_listeners: vec![ListenerBlock {
                    id: "lst_reset".to_string(),
                    name: "reset".to_string(),
                    kind: SpawnListenerKind::Listener,
                    event_name: None,
                    auto_spawn: true,
                    var_name: Some("resetthread".to_string()),
                    params: vec![],
                    body: reset_body,
                }],
                phases: vec![
                    PhaseBlock {
                        id: "p_cp1".to_string(),
                        name: "cp1".to_string(),
                        params: vec![],
                        body: cp1_body,
                        local_listeners: vec![],
                        local_functions: vec![],
                    },
                    PhaseBlock {
                        id: "p_cp2".to_string(),
                        name: "cp2".to_string(),
                        params: vec![],
                        body: cp2_body,
                        local_listeners: vec![],
                        local_functions: vec![],
                    },
                ],
            }],
            functions: vec![FunctionBlock {
                id: "fn_gl".to_string(),
                name: "generic_listener".to_string(),
                params: vec![],
                body: BlockGraph::new(),
            }],
            listeners: vec![],
        };

        let Ok(code) = compile_module(&module, catalog) else {
            panic!("compile_module failed");
        };
        let expected = "\
testmission = CreateThread(\"testmission\")

testmission:
\tLocal(\"thread\", _this)
\tLocal(\"missionpanel\", CreateMissionPanel())
\tLocal(\"resetthread\", CreateListener(\"reset\"))
\tthread.Goto(\"cp1\")
\treset:
\t\tif _stagechanged & _state.Position.stage == \"Apart\"
\t\t\tthread.Goto(\"cp1\")
\tcp1:
\t\tarea = CreateArea(type=\"sphere\", stage=\"Residence\", x=(-26.6), y=(-0.1), z=(-120), r=1.6, compass=false)
\t\tzone = CreateZone(area)
\t\tmissionpanel.SetVisible(true)
\t\tcondition = CreateCondition(\"[Exposed_Front,Exposed_Hip,!Exposed_All]\")
\t\tlistener = CreateListenerLocal(\"generic_listener\", nextcheckpoint=\"cp2\", maxduration=5, panelmode=2)
\tcp2:
\t\tDropItem(itemtype=\"Coat\", stage=\"Residence\", x=(-26.6), y=(-0.1), z=(-120))
\t\tlastzone = null

generic_listener:
";
        assert_eq!(code, expected);
    }

    #[test]
    fn test_compile_multi_flow_isolation_and_unconditional_auto_goto() {
        let catalog = ApiCatalog::global();

        // flow1 init_body 含外部线程 Goto 与条件 If->Goto，均不应抑制 flow1 自动进入 cp1
        let mut init_body = BlockGraph::new();
        let n_ext_goto = Node::new(
            "n_ext",
            NodeKind::Goto {
                thread_expr: Some("side_quest".to_string()),
                target_label: Some("s1".to_string()),
            },
        );
        let mut n_if = Node::new("n_if", NodeKind::If { elseif_count: 0 });
        n_if.params
            .insert("cond".to_string(), ParamValue::expr("skip_first"));
        let n_cond_goto = Node::new(
            "n_cg",
            NodeKind::Goto {
                thread_expr: None,
                target_label: Some("cp2".to_string()),
            },
        );
        for n in [n_ext_goto, n_if, n_cond_goto] {
            let _ = init_body.add_node(n);
        }
        let _ = init_body.add_edge(Edge::flow("ef1", "n_ext", "out_flow", "n_if", "in_flow"));
        let _ = init_body.add_edge(Edge::flow("ef2", "n_if", "out_true", "n_cg", "in_flow"));

        let module = MissionModule {
            id: "mod_multi".to_string(),
            name: "multi".to_string(),
            init: BlockGraph::new(),
            flows: vec![
                MissionFlow {
                    id: "f1".to_string(),
                    name: "main_flow".to_string(),
                    var_name: "thread".to_string(),
                    auto_start: true,
                    shared_vars: vec![SharedVarDecl {
                        name: "count".to_string(),
                        init: ParamValue::number(0.0),
                    }],
                    init_body,
                    local_listeners: vec![ListenerBlock {
                        id: "l1".to_string(),
                        name: "reset_a".to_string(),
                        kind: SpawnListenerKind::Listener,
                        event_name: None,
                        auto_spawn: true,
                        var_name: Some("reset_lst".to_string()),
                        params: vec![],
                        body: BlockGraph::new(),
                    }],
                    phases: vec![
                        PhaseBlock {
                            id: "p1".to_string(),
                            name: "cp1".to_string(),
                            params: vec![],
                            body: BlockGraph::new(),
                            local_listeners: vec![],
                        local_functions: vec![],
                        },
                        PhaseBlock {
                            id: "p2".to_string(),
                            name: "cp2".to_string(),
                            params: vec![],
                            body: BlockGraph::new(),
                            local_listeners: vec![],
                        local_functions: vec![],
                        },
                    ],
                },
                MissionFlow {
                    id: "f2".to_string(),
                    name: "side_flow".to_string(),
                    var_name: "side_quest".to_string(),
                    auto_start: true,
                    shared_vars: vec![],
                    init_body: BlockGraph::new(),
                    local_listeners: vec![ListenerBlock {
                        id: "l2".to_string(),
                        name: "reset_b".to_string(),
                        kind: SpawnListenerKind::Listener,
                        event_name: None,
                        auto_spawn: true,
                        var_name: Some("reset_lst".to_string()), // 允许不同 MissionFlow 各自用同名局部句柄
                        params: vec![],
                        body: BlockGraph::new(),
                    }],
                    phases: vec![PhaseBlock {
                        id: "s1".to_string(),
                        name: "s1".to_string(),
                        params: vec![],
                        body: BlockGraph::new(),
                        local_listeners: vec![],
                        local_functions: vec![],
                    }],
                },
            ],
            functions: vec![],
            listeners: vec![],
        };

        let Ok(code) = compile_module(&module, catalog) else {
            panic!("compile_module failed");
        };
        let expected = "\
thread = CreateThread(\"main_flow\")
side_quest = CreateThread(\"side_flow\")

main_flow:
\tLocal(\"thread\", _this)
\tLocal(\"count\", 0)
\tLocal(\"reset_lst\", CreateListener(\"reset_a\"))
\tthread.Goto(\"cp1\")
\tside_quest.Goto(\"s1\")
\tif skip_first
\t\tthread.Goto(\"cp2\")
\treset_a:
\tcp1:
\tcp2:

side_flow:
\tLocal(\"thread\", _this)
\tLocal(\"reset_lst\", CreateListener(\"reset_b\"))
\tthread.Goto(\"s1\")
\treset_b:
\ts1:
";
        assert_eq!(code, expected);
    }

    #[test]
    fn test_compile_messenger_snapshot_ref_in_map_and_dynamic_goto() {
        let catalog = ApiCatalog::global();
        let mut body = BlockGraph::new();

        let mut n_snap = Node::new(
            "n_snap",
            NodeKind::ApiCall {
                api_id: "create_snapshot".to_string(),
            },
        );
        n_snap.params.insert(
            "position".to_string(),
            ParamValue::Literal(ApiDefaultValue::Vec3([0.0, 1.5, 0.0])),
        );
        n_snap.params.insert(
            "direction".to_string(),
            ParamValue::Literal(ApiDefaultValue::Vec3([0.0, 90.0, 0.0])),
        );
        n_snap.result_var = Some("snapshotobject".to_string());

        let mut n_goto = Node::new(
            "n_goto",
            NodeKind::Goto {
                thread_expr: None,
                target_label: None,
            },
        );
        n_goto
            .params
            .insert("label".to_string(), ParamValue::expr("nextstep"));
        n_goto.params.insert(
            "params".to_string(),
            ParamValue::Map(vec![(
                "sso".to_string(),
                ParamValue::ref_port("n_snap", "out_snapshot"),
            )]),
        );

        let _ = body.add_node(n_snap);
        let _ = body.add_node(n_goto);
        let _ = body.add_edge(Edge::flow("ef", "n_snap", "out_flow", "n_goto", "in_flow"));

        let module = MissionModule {
            id: "mod_msg".to_string(),
            name: "msg".to_string(),
            init: BlockGraph::new(),
            flows: vec![],
            functions: vec![FunctionBlock {
                id: "fn_step".to_string(),
                name: "messenger_step".to_string(),
                params: vec!["nextstep".to_string()],
                body,
            }],
            listeners: vec![],
        };

        let Ok(code) = compile_module(&module, catalog) else {
            panic!("compile_module failed");
        };
        let expected = "\
messenger_step:
\tsnapshotobject = CreateSnapshot(position=Vector(0, 1.5, 0), direction=Vector(0, 90, 0))
\t_this.Goto(nextstep, sso=snapshotobject)
";
        assert_eq!(code, expected);
    }

    #[test]
    fn test_lower_if_branch_bound_outputs_do_not_leak_to_sibling_branch() {
        let catalog = ApiCatalog::global();
        let mut g = BlockGraph::new();

        let mut n_if = Node::new("n_if", NodeKind::If { elseif_count: 0 });
        n_if.params.insert("cond".to_string(), ParamValue::bool(true));

        let mut n_area = Node::new(
            "n_area",
            NodeKind::ApiCall {
                api_id: "create_area_sphere".to_string(),
            },
        );
        n_area.result_var = Some("area".to_string());
        n_area
            .params
            .insert("type".to_string(), ParamValue::string("sphere"));
        n_area
            .params
            .insert("stage".to_string(), ParamValue::string("Residence"));
        n_area.params.insert("x".to_string(), ParamValue::number(0.0));
        n_area.params.insert("y".to_string(), ParamValue::number(0.0));
        n_area.params.insert("z".to_string(), ParamValue::number(0.0));
        n_area.params.insert("r".to_string(), ParamValue::number(1.0));

        let n_log = Node::new(
            "n_log",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );

        for n in [n_if, n_area, n_log] {
            let _ = g.add_node(n);
        }
        let _ = g.add_edge(Edge::flow("e1", "n_if", "out_true", "n_area", "in_flow"));
        let _ = g.add_edge(Edge::flow("e2", "n_if", "out_false", "n_log", "in_flow"));
        let _ = g.add_edge(Edge::data("ed", "n_area", "out_area", "n_log", "output"));

        let module = MissionModule {
            id: "mod_leak".to_string(),
            name: "leak".to_string(),
            init: g,
            flows: vec![],
            functions: vec![],
            listeners: vec![],
        };

        // 既被验证器拦截，直接降级也因作用域隔离而拒绝跨分支引用
        assert!(compile_module(&module, catalog).is_err());
        assert!(lower_module_to_ast(&module, catalog).is_err());
    }

    #[test]
    fn test_mission_flow_full_branch_if_goto_skips_default_and_early_return_keeps_listeners() {
        let catalog = ApiCatalog::global();

        // Case 1: If 双分支均 Goto 当前线程（无 out_next），不应再发射额外默认 thread.Goto("cp1")
        let mut full_if_body = BlockGraph::new();
        let mut n_if = Node::new("n_if", NodeKind::If { elseif_count: 0 });
        n_if.params
            .insert("cond".to_string(), ParamValue::expr("skip_first"));
        let n_goto_t = Node::new(
            "n_gt",
            NodeKind::Goto {
                thread_expr: None,
                target_label: Some("cp2".to_string()),
            },
        );
        let n_goto_f = Node::new(
            "n_gf",
            NodeKind::Goto {
                thread_expr: None,
                target_label: Some("cp1".to_string()),
            },
        );
        for n in [n_if, n_goto_t, n_goto_f] {
            let _ = full_if_body.add_node(n);
        }
        let _ = full_if_body.add_edge(Edge::flow("ef1", "n_if", "out_true", "n_gt", "in_flow"));
        let _ = full_if_body.add_edge(Edge::flow("ef2", "n_if", "out_false", "n_gf", "in_flow"));

        let mod_full = MissionModule {
            id: "mod_full".to_string(),
            name: "full".to_string(),
            init: BlockGraph::new(),
            flows: vec![MissionFlow {
                id: "f_full".to_string(),
                name: "full_flow".to_string(),
                var_name: "full_thread".to_string(),
                auto_start: true,
                shared_vars: vec![],
                init_body: full_if_body,
                local_listeners: vec![],
                phases: vec![
                    PhaseBlock {
                        id: "p1".to_string(),
                        name: "cp1".to_string(),
                        params: vec![],
                        body: BlockGraph::new(),
                        local_listeners: vec![],
                        local_functions: vec![],
                    },
                    PhaseBlock {
                        id: "p2".to_string(),
                        name: "cp2".to_string(),
                        params: vec![],
                        body: BlockGraph::new(),
                        local_listeners: vec![],
                        local_functions: vec![],
                    },
                ],
            }],
            functions: vec![],
            listeners: vec![],
        };
        let Ok(code_full) = compile_module(&mod_full, catalog) else {
            panic!("compile_module failed");
        };
        let expected_full = "\
full_thread = CreateThread(\"full_flow\")

full_flow:
\tLocal(\"thread\", _this)
\tif skip_first
\t\tthread.Goto(\"cp2\")
\telse
\t\tthread.Goto(\"cp1\")
\tcp1:
\tcp2:
";
        assert_eq!(code_full, expected_full);

        // Case 2: init_body 含 return 时，flow.local_listeners 的 auto_spawn 仍先于 return 执行
        let mut ret_body = BlockGraph::new();
        let _ = ret_body.add_node(Node::new("n_ret", NodeKind::Return { has_value: false }));
        let mod_ret = MissionModule {
            id: "mod_ret".to_string(),
            name: "ret".to_string(),
            init: BlockGraph::new(),
            flows: vec![MissionFlow {
                id: "f_ret".to_string(),
                name: "ret_flow".to_string(),
                var_name: "ret_thread".to_string(),
                auto_start: true,
                shared_vars: vec![],
                init_body: ret_body,
                local_listeners: vec![ListenerBlock {
                    id: "l_early".to_string(),
                    name: "watch".to_string(),
                    kind: SpawnListenerKind::Listener,
                    event_name: None,
                    auto_spawn: true,
                    var_name: Some("watch_lst".to_string()),
                    params: vec![],
                    body: BlockGraph::new(),
                }],
                phases: vec![],
            }],
            functions: vec![],
            listeners: vec![],
        };
        let Ok(code_ret) = compile_module(&mod_ret, catalog) else {
            panic!("compile_module failed");
        };
        let expected_ret = "\
ret_thread = CreateThread(\"ret_flow\")

ret_flow:
\tLocal(\"thread\", _this)
\tLocal(\"watch_lst\", CreateListener(\"watch\"))
\treturn
\twatch:
";
        assert_eq!(code_ret, expected_ret);
    }

    #[test]
    fn test_m1_7_1_and_2_bind_local_local_functions_var_and_op_lowering() {
        use crate::graph::v3::{ParamBinaryOp, ParamUnaryOp};

        let catalog = ApiCatalog::global();

        // init_body: bind_local CreateMissionPanel() -> Local("hud", CreateMissionPanel())
        let mut init_body = BlockGraph::new();
        let mut n_panel = Node::new(
            "n_hud",
            NodeKind::ApiCall {
                api_id: "create_mission_panel".to_string(),
            },
        );
        n_panel.result_var = Some("hud".to_string());
        n_panel.bind_local = true;
        let _ = init_body.add_node(n_panel);

        // phase step1: MethodCall + ParamValue::Var + ParamValue::Op + local_functions callback
        let mut step1_body = BlockGraph::new();
        let mut n_set_text = Node::new(
            "n_txt",
            NodeKind::MethodCall {
                object_type: Some("MissionPanel".to_string()),
                method: "SetText".to_string(),
            },
        );
        n_set_text
            .params
            .insert("target".to_string(), ParamValue::var("hud"));
        n_set_text.params.insert(
            "text".to_string(),
            ParamValue::member(
                ParamValue::index(ParamValue::var("rows"), ParamValue::number(0.0)),
                "caption",
            ),
        );
        let mut n_gauge = Node::new(
            "n_gauge",
            NodeKind::MethodCall {
                object_type: Some("MissionPanel".to_string()),
                method: "SetGaugeProgress".to_string(),
            },
        );
        n_gauge
            .params
            .insert("target".to_string(), ParamValue::var("hud"));
        n_gauge.params.insert(
            "progress".to_string(),
            ParamValue::binary(
                ParamBinaryOp::Div,
                ParamValue::var("timer"),
                ParamValue::unary(ParamUnaryOp::Neg, ParamValue::number(2.5)),
            ),
        );
        let _ = step1_body.add_node(n_set_text);
        let _ = step1_body.add_node(n_gauge);
        let _ = step1_body.add_edge(Edge::flow("e1", "n_txt", "out_flow", "n_gauge", "in_flow"));

        let mut cb_body = BlockGraph::new();
        let mut cb_ret = Node::new("cb_ret", NodeKind::Return { has_value: true });
        cb_ret.params.insert(
            "value".to_string(),
            ParamValue::binary(
                ParamBinaryOp::Ne,
                ParamValue::var("data"),
                ParamValue::Null,
            ),
        );
        let _ = cb_body.add_node(cb_ret);

        let module = MissionModule {
            id: "mod_m17".to_string(),
            name: "main".to_string(),
            init: BlockGraph::new(),
            flows: vec![MissionFlow {
                id: "flow_m17".to_string(),
                name: "main".to_string(),
                var_name: "main_thread".to_string(),
                auto_start: true,
                shared_vars: vec![SharedVarDecl {
                    name: "timer".to_string(),
                    init: ParamValue::number(0.0),
                }],
                init_body,
                local_listeners: vec![],
                phases: vec![PhaseBlock {
                    id: "p_step1".to_string(),
                    name: "step1".to_string(),
                    params: vec!["rows".to_string()],
                    body: step1_body,
                    local_listeners: vec![],
                    local_functions: vec![FunctionBlock {
                        id: "fn_cb".to_string(),
                        name: "gallery_callback".to_string(),
                        params: vec!["data".to_string()],
                        body: cb_body,
                    }],
                }],
            }],
            functions: vec![],
            listeners: vec![],
        };

        let Ok(code) = compile_module(&module, catalog) else {
            panic!("compile_module failed");
        };
        let expected = "\
main_thread = CreateThread(\"main\")

main:
\tLocal(\"thread\", _this)
\tLocal(\"timer\", 0)
\tthread.Goto(\"step1\")
\tLocal(\"hud\", CreateMissionPanel())
\tstep1:
\t\thud.SetText(rows[0].caption)
\t\thud.SetGaugeProgress(timer / (-2.5))
\t\tgallery_callback:
\t\t\treturn data != null
";
        assert_eq!(code, expected);
    }

    #[test]
    fn test_m1_7_3_wait_seconds_linear_and_passthrough() {
        let catalog = ApiCatalog::global();
        let mut init_body = BlockGraph::new();
        let mut n_hud = Node::new(
            "n_hud",
            NodeKind::ApiCall {
                api_id: "create_mission_panel".to_string(),
            },
        );
        n_hud.result_var = Some("hud".to_string());
        n_hud.bind_local = true;
        let _ = init_body.add_node(n_hud);

        let mut step1_body = BlockGraph::new();
        let mut n_msg = Node::new(
            "n_msg",
            NodeKind::SetVar {
                target: "msg".to_string(),
                op: GraphAssignOp::Assign,
            },
        );
        n_msg
            .params
            .insert("value".to_string(), ParamValue::string("Ready"));
        let mut n_wait = Node::new(
            "n_wait",
            NodeKind::Macro {
                macro_id: "wait_seconds".to_string(),
            },
        );
        n_wait
            .params
            .insert("seconds".to_string(), ParamValue::number(1.5));
        let mut n_after = Node::new(
            "n_after",
            NodeKind::MethodCall {
                object_type: Some("MissionPanel".to_string()),
                method: "SetText".to_string(),
            },
        );
        n_after
            .params
            .insert("target".to_string(), ParamValue::var("hud"));
        n_after
            .params
            .insert("text".to_string(), ParamValue::var("msg"));

        for n in [n_msg, n_wait, n_after] {
            let _ = step1_body.add_node(n);
        }
        let _ = step1_body.add_edge(Edge::flow("e1", "n_msg", "out_flow", "n_wait", "in_flow"));
        let _ = step1_body.add_edge(Edge::flow(
            "e2",
            "n_wait",
            "out_flow",
            "n_after",
            "in_flow",
        ));

        let module = MissionModule {
            id: "mod_wait_lin".to_string(),
            name: "main".to_string(),
            init: BlockGraph::new(),
            flows: vec![MissionFlow {
                id: "flow_w".to_string(),
                name: "main".to_string(),
                var_name: "main_thread".to_string(),
                auto_start: true,
                shared_vars: vec![],
                init_body,
                local_listeners: vec![],
                phases: vec![PhaseBlock {
                    id: "p1".to_string(),
                    name: "step1".to_string(),
                    params: vec![],
                    body: step1_body,
                    local_listeners: vec![],
                    local_functions: vec![],
                }],
            }],
            functions: vec![],
            listeners: vec![],
        };

        let Ok(code) = compile_module(&module, catalog) else {
            panic!("compile_module failed");
        };
        let expected = "\
main_thread = CreateThread(\"main\")

main:
\tLocal(\"thread\", _this)
\tthread.Goto(\"step1\")
\tLocal(\"hud\", CreateMissionPanel())
\tstep1:
\t\tmsg = \"Ready\"
\t\tLocal(\"__cm2_wait_t_1\", 0)
\t\tLocal(\"__cm2_wait_h_1\", CreateListenerLocal(\"__cm2_wait_l_1\"))
\t\t__cm2_wait_l_1:
\t\t\t__cm2_wait_t_1 += _timediff
\t\t\tif __cm2_wait_t_1 >= 1.5
\t\t\t\t__cm2_wait_h_1 = null
\t\t\t\tthread.Goto(\"__cm2_wait_next_1\", msg=msg)
\t__cm2_wait_next_1:
\t\thud.SetText(msg)
";
        assert_eq!(code, expected);
    }

    #[test]
    fn test_m1_7_3_wait_seconds_inside_if_splits_continuation_with_sibling_else() {
        let catalog = ApiCatalog::global();
        let mut step_body = BlockGraph::new();

        let mut n_if = Node::new("n_if", NodeKind::If { elseif_count: 0 });
        n_if.params
            .insert("cond".to_string(), ParamValue::var("flag"));
        let mut n_wait = Node::new(
            "n_wait",
            NodeKind::Macro {
                macro_id: "wait_seconds".to_string(),
            },
        );
        n_wait
            .params
            .insert("seconds".to_string(), ParamValue::number(2.0));
        let mut n_then_after = Node::new(
            "n_then_after",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        n_then_after
            .params
            .insert("output".to_string(), ParamValue::string("after_wait"));
        let mut n_else = Node::new(
            "n_else",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        n_else
            .params
            .insert("output".to_string(), ParamValue::string("fast_else"));
        let mut n_next = Node::new(
            "n_next",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        n_next
            .params
            .insert("output".to_string(), ParamValue::string("after_if"));

        for n in [n_if, n_wait, n_then_after, n_else, n_next] {
            let _ = step_body.add_node(n);
        }
        let _ = step_body.add_edge(Edge::flow("e1", "n_if", "out_true", "n_wait", "in_flow"));
        let _ = step_body.add_edge(Edge::flow(
            "e2",
            "n_wait",
            "out_flow",
            "n_then_after",
            "in_flow",
        ));
        let _ = step_body.add_edge(Edge::flow("e4", "n_if", "out_false", "n_else", "in_flow"));
        let _ = step_body.add_edge(Edge::flow("e6", "n_if", "out_next", "n_next", "in_flow"));

        let module = MissionModule {
            id: "mod_wait_if".to_string(),
            name: "main".to_string(),
            init: BlockGraph::new(),
            flows: vec![MissionFlow {
                id: "flow_w_if".to_string(),
                name: "main".to_string(),
                var_name: "main_thread".to_string(),
                auto_start: true,
                shared_vars: vec![SharedVarDecl {
                    name: "flag".to_string(),
                    init: ParamValue::bool(true),
                }],
                init_body: BlockGraph::new(),
                local_listeners: vec![],
                phases: vec![PhaseBlock {
                    id: "p1".to_string(),
                    name: "step1".to_string(),
                    params: vec![],
                    body: step_body,
                    local_listeners: vec![],
                    local_functions: vec![],
                }],
            }],
            functions: vec![],
            listeners: vec![],
        };

        let Ok(code) = compile_module(&module, catalog) else {
            panic!("compile_module failed");
        };
        let expected = "\
main_thread = CreateThread(\"main\")

main:
\tLocal(\"thread\", _this)
\tLocal(\"flag\", true)
\tthread.Goto(\"step1\")
\tstep1:
\t\tif flag
\t\t\tLocal(\"__cm2_wait_t_1\", 0)
\t\t\tLocal(\"__cm2_wait_h_1\", CreateListenerLocal(\"__cm2_wait_l_1\"))
\t\t\treturn
\t\telse
\t\t\tLog(\"fast_else\")
\t\tLog(\"after_if\")
\t\t__cm2_wait_l_1:
\t\t\t__cm2_wait_t_1 += _timediff
\t\t\tif __cm2_wait_t_1 >= 2
\t\t\t\t__cm2_wait_h_1 = null
\t\t\t\tthread.Goto(\"__cm2_wait_next_1\")
\t__cm2_wait_next_1:
\t\tLog(\"after_wait\")
\t\tLog(\"after_if\")
";
        assert_eq!(code, expected);
    }

    #[test]
    fn test_m1_7_3_wait_seconds_symbol_collision_avoidance() {
        let catalog = ApiCatalog::global();
        let mut step_body = BlockGraph::new();
        let mut n_set = Node::new(
            "n_set",
            NodeKind::SetVar {
                target: "__cm2_wait_t_1".to_string(),
                op: GraphAssignOp::Assign,
            },
        );
        n_set
            .params
            .insert("value".to_string(), ParamValue::number(42.0));
        let mut n_wait = Node::new(
            "n_wait",
            NodeKind::Macro {
                macro_id: "wait_seconds".to_string(),
            },
        );
        n_wait
            .params
            .insert("seconds".to_string(), ParamValue::number(1.0));
        let mut n_after = Node::new(
            "n_after",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        n_after
            .params
            .insert("output".to_string(), ParamValue::string("done"));
        for n in [n_set, n_wait, n_after] {
            let _ = step_body.add_node(n);
        }
        let _ = step_body.add_edge(Edge::flow("e1", "n_set", "out_flow", "n_wait", "in_flow"));
        let _ = step_body.add_edge(Edge::flow(
            "e2",
            "n_wait",
            "out_flow",
            "n_after",
            "in_flow",
        ));

        let module = MissionModule {
            id: "mod_col".to_string(),
            name: "main".to_string(),
            init: BlockGraph::new(),
            flows: vec![MissionFlow {
                id: "flow_col".to_string(),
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
                    body: step_body,
                    local_listeners: vec![],
                    local_functions: vec![],
                }],
            }],
            functions: vec![],
            listeners: vec![],
        };

        let Ok(code) = compile_module(&module, catalog) else {
            panic!("compile_module failed");
        };
        assert!(code.contains("Local(\"__cm2_wait_t_2\", 0)"));
        assert!(!code.contains("Local(\"__cm2_wait_t_1\", 0)"));
    }

    #[test]
    fn test_m1_7_3_rejects_wait_seconds_in_disallowed_contexts() {
        let catalog = ApiCatalog::global();
        let make_wait = || {
            let mut n = Node::new(
                "n_wait",
                NodeKind::Macro {
                    macro_id: "wait_seconds".to_string(),
                },
            );
            n.params
                .insert("seconds".to_string(), ParamValue::number(1.0));
            n
        };

        // 1) inside While loop
        let mut loop_body = BlockGraph::new();
        let mut n_while = Node::new("n_w", NodeKind::While);
        n_while
            .params
            .insert("cond".to_string(), ParamValue::bool(true));
        let _ = loop_body.add_node(n_while);
        let _ = loop_body.add_node(make_wait());
        let _ = loop_body.add_edge(Edge::flow("e1", "n_w", "out_body", "n_wait", "in_flow"));
        let mod_loop = MissionModule {
            id: "m_loop".to_string(),
            name: "main".to_string(),
            init: BlockGraph::new(),
            flows: vec![MissionFlow {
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
                    body: loop_body,
                    local_listeners: vec![],
                    local_functions: vec![],
                }],
            }],
            functions: vec![],
            listeners: vec![],
        };
        let Err(err_loop) = compile_module(&mod_loop, catalog) else {
            panic!("expected loop error");
        };
        assert!(err_loop.to_string().contains("ASYNC_MACRO_IN_LOOP"));

        // 2) inside Listener
        let mut lst_body = BlockGraph::new();
        let _ = lst_body.add_node(make_wait());
        let mod_lst = MissionModule {
            id: "m_lst".to_string(),
            name: "main".to_string(),
            init: BlockGraph::new(),
            flows: vec![],
            functions: vec![],
            listeners: vec![ListenerBlock {
                id: "l1".to_string(),
                name: "lst".to_string(),
                kind: crate::graph::v3::SpawnListenerKind::Listener,
                event_name: None,
                auto_spawn: true,
                var_name: Some("lst_h".to_string()),
                params: vec![],
                body: lst_body,
            }],
        };
        let Err(err_lst) = compile_module(&mod_lst, catalog) else {
            panic!("expected listener context error");
        };
        assert!(err_lst.to_string().contains("INVALID_ASYNC_MACRO_CONTEXT"));

        // 3) inside phased init_body
        let mut init_body = BlockGraph::new();
        let _ = init_body.add_node(make_wait());
        let mod_phased_init = MissionModule {
            id: "m_init".to_string(),
            name: "main".to_string(),
            init: BlockGraph::new(),
            flows: vec![MissionFlow {
                id: "f1".to_string(),
                name: "main".to_string(),
                var_name: "main_thread".to_string(),
                auto_start: true,
                shared_vars: vec![],
                init_body,
                local_listeners: vec![],
                phases: vec![PhaseBlock {
                    id: "p1".to_string(),
                    name: "step1".to_string(),
                    params: vec![],
                    body: BlockGraph::new(),
                    local_listeners: vec![],
                    local_functions: vec![],
                }],
            }],
            functions: vec![],
            listeners: vec![],
        };
        let Err(err_init) = compile_module(&mod_phased_init, catalog) else {
            panic!("expected phased init_body context error");
        };
        assert!(err_init.to_string().contains("INVALID_ASYNC_MACRO_CONTEXT"));
    }

    #[test]
    fn test_m1_7_3_consecutive_waits_inside_if_do_not_duplicate_out_next() {
        let catalog = ApiCatalog::global();
        let mut step_body = BlockGraph::new();

        let mut n_if = Node::new("n_if", NodeKind::If { elseif_count: 0 });
        n_if.params
            .insert("cond".to_string(), ParamValue::var("flag"));
        let mut n_w1 = Node::new(
            "n_w1",
            NodeKind::Macro {
                macro_id: "wait_seconds".to_string(),
            },
        );
        n_w1.params
            .insert("seconds".to_string(), ParamValue::number(1.0));
        let mut n_mid = Node::new(
            "n_mid",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        n_mid
            .params
            .insert("output".to_string(), ParamValue::string("mid"));
        let mut n_w2 = Node::new(
            "n_w2",
            NodeKind::Macro {
                macro_id: "wait_seconds".to_string(),
            },
        );
        n_w2.params
            .insert("seconds".to_string(), ParamValue::number(2.0));
        let mut n_after2 = Node::new(
            "n_after2",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        n_after2
            .params
            .insert("output".to_string(), ParamValue::string("after2"));
        let mut n_join = Node::new(
            "n_join",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        n_join
            .params
            .insert("output".to_string(), ParamValue::string("join"));

        for n in [n_if, n_w1, n_mid, n_w2, n_after2, n_join] {
            let _ = step_body.add_node(n);
        }
        let _ = step_body.add_edge(Edge::flow("e1", "n_if", "out_true", "n_w1", "in_flow"));
        let _ = step_body.add_edge(Edge::flow("e2", "n_w1", "out_flow", "n_mid", "in_flow"));
        let _ = step_body.add_edge(Edge::flow("e3", "n_mid", "out_flow", "n_w2", "in_flow"));
        let _ = step_body.add_edge(Edge::flow(
            "e4",
            "n_w2",
            "out_flow",
            "n_after2",
            "in_flow",
        ));
        let _ = step_body.add_edge(Edge::flow("e5", "n_if", "out_next", "n_join", "in_flow"));

        let module = MissionModule {
            id: "mod_seq_waits".to_string(),
            name: "main".to_string(),
            init: BlockGraph::new(),
            flows: vec![MissionFlow {
                id: "flow_seq".to_string(),
                name: "main".to_string(),
                var_name: "main_thread".to_string(),
                auto_start: true,
                shared_vars: vec![SharedVarDecl {
                    name: "flag".to_string(),
                    init: ParamValue::bool(true),
                }],
                init_body: BlockGraph::new(),
                local_listeners: vec![],
                phases: vec![PhaseBlock {
                    id: "p1".to_string(),
                    name: "step1".to_string(),
                    params: vec![],
                    body: step_body,
                    local_listeners: vec![],
                    local_functions: vec![],
                }],
            }],
            functions: vec![],
            listeners: vec![],
        };

        let Ok(code) = compile_module(&module, catalog) else {
            panic!("compile_module failed");
        };
        let expected = "\
main_thread = CreateThread(\"main\")

main:
\tLocal(\"thread\", _this)
\tLocal(\"flag\", true)
\tthread.Goto(\"step1\")
\tstep1:
\t\tif flag
\t\t\tLocal(\"__cm2_wait_t_2\", 0)
\t\t\tLocal(\"__cm2_wait_h_2\", CreateListenerLocal(\"__cm2_wait_l_2\"))
\t\t\treturn
\t\tLog(\"join\")
\t\t__cm2_wait_l_2:
\t\t\t__cm2_wait_t_2 += _timediff
\t\t\tif __cm2_wait_t_2 >= 1
\t\t\t\t__cm2_wait_h_2 = null
\t\t\t\tthread.Goto(\"__cm2_wait_next_2\")
\t__cm2_wait_next_1:
\t\tLog(\"after2\")
\t\tLog(\"join\")
\t__cm2_wait_next_2:
\t\tLog(\"mid\")
\t\tLocal(\"__cm2_wait_t_1\", 0)
\t\tLocal(\"__cm2_wait_h_1\", CreateListenerLocal(\"__cm2_wait_l_1\"))
\t\t__cm2_wait_l_1:
\t\t\t__cm2_wait_t_1 += _timediff
\t\t\tif __cm2_wait_t_1 >= 2
\t\t\t\t__cm2_wait_h_1 = null
\t\t\t\tthread.Goto(\"__cm2_wait_next_1\")
";
        assert_eq!(code, expected);
    }

    #[test]
    fn test_p1_1_phase_auto_spawn_precedes_early_return_and_blocks_macro_with_local_labels() {
        let catalog = ApiCatalog::global();

        // 1) auto_spawn: true 局部监听器置于 phase.body 之前，不被 early return 跳过
        let mut body_ret = BlockGraph::new();
        let _ = body_ret.add_node(Node::new("n_ret", NodeKind::Return { has_value: false }));
        let mod_ret = MissionModule {
            id: "m_ret".to_string(),
            name: "main".to_string(),
            init: BlockGraph::new(),
            flows: vec![MissionFlow {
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
                    body: body_ret,
                    local_listeners: vec![ListenerBlock {
                        id: "ll1".to_string(),
                        name: "tick".to_string(),
                        kind: SpawnListenerKind::Listener,
                        event_name: None,
                        auto_spawn: true,
                        var_name: Some("tick_h".to_string()),
                        params: vec![],
                        body: BlockGraph::new(),
                    }],
                    local_functions: vec![],
                }],
            }],
            functions: vec![],
            listeners: vec![],
        };
        let Ok(code_ret) = compile_module(&mod_ret, catalog) else {
            panic!("compile_module failed");
        };
        let expected_ret = "\
main_thread = CreateThread(\"main\")

main:
\tLocal(\"thread\", _this)
\tthread.Goto(\"step1\")
\tstep1:
\t\tLocal(\"tick_h\", CreateListener(\"tick\"))
\t\treturn
\t\ttick:
";
        assert_eq!(code_ret, expected_ret);

        // 2) 同阶段有 local_listeners 时禁止 wait_seconds
        let mut body_wait = BlockGraph::new();
        let mut n_w = Node::new(
            "n_w",
            NodeKind::Macro {
                macro_id: "wait_seconds".to_string(),
            },
        );
        n_w.params
            .insert("seconds".to_string(), ParamValue::number(1.0));
        let _ = body_wait.add_node(n_w);
        let mod_blocked = MissionModule {
            id: "m_blk".to_string(),
            name: "main".to_string(),
            init: BlockGraph::new(),
            flows: vec![MissionFlow {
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
                    body: body_wait,
                    local_listeners: vec![ListenerBlock {
                        id: "ll1".to_string(),
                        name: "tick".to_string(),
                        kind: SpawnListenerKind::Listener,
                        event_name: None,
                        auto_spawn: false,
                        var_name: None,
                        params: vec![],
                        body: BlockGraph::new(),
                    }],
                    local_functions: vec![],
                }],
            }],
            functions: vec![],
            listeners: vec![],
        };
        let Err(err_blk) = compile_module(&mod_blocked, catalog) else {
            panic!("expected INVALID_ASYNC_MACRO_CONTEXT");
        };
        assert!(err_blk.to_string().contains("INVALID_ASYNC_MACRO_CONTEXT"));
    }

    #[test]
    fn test_p2_2_and_p2_3_underscore_user_var_passthrough_and_non_literal_wait_cache() {
        let catalog = ApiCatalog::global();
        let mut step_body = BlockGraph::new();

        let mut n_set = Node::new(
            "n_set",
            NodeKind::SetVar {
                target: "_delay_msg".to_string(),
                op: GraphAssignOp::Assign,
            },
        );
        n_set
            .params
            .insert("value".to_string(), ParamValue::string("Done"));

        let mut n_wait = Node::new(
            "n_wait",
            NodeKind::Macro {
                macro_id: "wait_seconds".to_string(),
            },
        );
        n_wait.params.insert(
            "seconds".to_string(),
            ParamValue::binary(
                ParamBinaryOp::Add,
                ParamValue::var("base_sec"),
                ParamValue::number(1.0),
            ),
        );

        let mut n_log = Node::new(
            "n_log",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        n_log
            .params
            .insert("output".to_string(), ParamValue::var("_delay_msg"));

        for n in [n_set, n_wait, n_log] {
            let _ = step_body.add_node(n);
        }
        let _ = step_body.add_edge(Edge::flow("e1", "n_set", "out_flow", "n_wait", "in_flow"));
        let _ = step_body.add_edge(Edge::flow("e2", "n_wait", "out_flow", "n_log", "in_flow"));

        let module = MissionModule {
            id: "mod_p2".to_string(),
            name: "main".to_string(),
            init: BlockGraph::new(),
            flows: vec![MissionFlow {
                id: "f_p2".to_string(),
                name: "main".to_string(),
                var_name: "main_thread".to_string(),
                auto_start: true,
                shared_vars: vec![SharedVarDecl {
                    name: "base_sec".to_string(),
                    init: ParamValue::number(2.0),
                }],
                init_body: BlockGraph::new(),
                local_listeners: vec![],
                phases: vec![PhaseBlock {
                    id: "p1".to_string(),
                    name: "step1".to_string(),
                    params: vec![],
                    body: step_body,
                    local_listeners: vec![],
                    local_functions: vec![],
                }],
            }],
            functions: vec![],
            listeners: vec![],
        };

        let Ok(code) = compile_module(&module, catalog) else {
            panic!("compile_module failed");
        };
        let expected = "\
main_thread = CreateThread(\"main\")

main:
\tLocal(\"thread\", _this)
\tLocal(\"base_sec\", 2)
\tthread.Goto(\"step1\")
\tstep1:
\t\t_delay_msg = \"Done\"
\t\tLocal(\"__cm2_wait_t_1\", 0)
\t\tLocal(\"__cm2_wait_d_1\", base_sec + 1)
\t\tLocal(\"__cm2_wait_h_1\", CreateListenerLocal(\"__cm2_wait_l_1\"))
\t\t__cm2_wait_l_1:
\t\t\t__cm2_wait_t_1 += _timediff
\t\t\tif __cm2_wait_t_1 >= __cm2_wait_d_1
\t\t\t\t__cm2_wait_h_1 = null
\t\t\t\tthread.Goto(\"__cm2_wait_next_1\", _delay_msg=_delay_msg)
\t__cm2_wait_next_1:
\t\tLog(_delay_msg)
";
        assert_eq!(code, expected);
    }
}
