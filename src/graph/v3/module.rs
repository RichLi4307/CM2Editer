//! v3 模块级图结构：`MissionModule`、`MissionFlow`、`PhaseBlock`、`FunctionBlock`、`ListenerBlock` 与 `BlockGraph`

use super::edge::{Edge, EdgeKind};
use super::node::{Node, SpawnListenerKind};
use super::value::ParamValue;
use crate::api::catalog::ApiCatalog;
use crate::error::{FlowError, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

fn default_true() -> bool {
    true
}

/// 单个代码块内部的有向节点图（仅容纳同块内的节点与 `Flow` / `Data` 边）
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct BlockGraph {
    /// 块内节点列表
    #[serde(default)]
    pub nodes: Vec<Node>,
    /// 块内连接边列表
    #[serde(default)]
    pub edges: Vec<Edge>,
}

impl BlockGraph {
    /// 创建一个空块图
    pub fn new() -> Self {
        Self::default()
    }

    /// 向块图中添加一个节点（若 `id` 重复则返回错误）
    pub fn add_node(&mut self, node: Node) -> Result<()> {
        if self.nodes.iter().any(|n| n.id == node.id) {
            return Err(FlowError::Validation(format!(
                "duplicate node id in block: {}",
                node.id
            )));
        }
        self.nodes.push(node);
        Ok(())
    }

    /// 按节点 ID 删除节点及其关联的所有边
    pub fn remove_node(&mut self, node_id: &str) -> Result<Node> {
        let Some(pos) = self.nodes.iter().position(|n| n.id == node_id) else {
            return Err(FlowError::NodeNotFound(node_id.to_string()));
        };
        let removed = self.nodes.remove(pos);
        self.edges
            .retain(|e| e.from.node != node_id && e.to.node != node_id);
        Ok(removed)
    }

    /// 按节点 ID 查找只读引用
    pub fn get_node(&self, node_id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == node_id)
    }

    /// 按节点 ID 查找可变引用
    pub fn get_node_mut(&mut self, node_id: &str) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == node_id)
    }

    /// 向块图中添加一条边（若 `id` 重复则返回错误）
    pub fn add_edge(&mut self, edge: Edge) -> Result<()> {
        if self.edges.iter().any(|e| e.id == edge.id) {
            return Err(FlowError::ConnectionError(format!(
                "duplicate edge id in block: {}",
                edge.id
            )));
        }
        self.edges.push(edge);
        Ok(())
    }

    /// 按边 ID 删除一条边
    pub fn remove_edge(&mut self, edge_id: &str) -> Result<Edge> {
        let Some(pos) = self.edges.iter().position(|e| e.id == edge_id) else {
            return Err(FlowError::ConnectionError(format!(
                "edge not found: {edge_id}"
            )));
        };
        Ok(self.edges.remove(pos))
    }

    /// 返回指向指定节点的所有入边
    pub fn incoming_edges(&self, node_id: &str) -> Vec<&Edge> {
        self.edges
            .iter()
            .filter(|e| e.to.node == node_id)
            .collect()
    }

    /// 返回从指定节点出发的所有出边
    pub fn outgoing_edges(&self, node_id: &str) -> Vec<&Edge> {
        self.edges
            .iter()
            .filter(|e| e.from.node == node_id)
            .collect()
    }

    /// 确定性地定位控制流入口节点 ID
    ///
    /// 规则：从所有**非辅助节点**且**拥有任意输入或输出 `Flow` 端口**的节点中，
    /// 筛选出没有入向 `EdgeKind::Flow` 边的节点；若有多个候选，按画布最左上 `(y, x, id)` 排序返回首个。
    /// 该规则确保仅有单个 `Return` / `Break` / `Goto` 等终结/无出流节点的块也能正确定位入口。
    pub fn entry_node_id(&self, catalog: &ApiCatalog) -> Option<&str> {
        let has_incoming_flow: HashSet<&str> = self
            .edges
            .iter()
            .filter(|e| e.kind == EdgeKind::Flow)
            .map(|e| e.to.node.as_str())
            .collect();

        let mut candidates: Vec<&Node> = self
            .nodes
            .iter()
            .filter(|n| {
                !n.is_auxiliary()
                    && n.has_any_flow_port(catalog)
                    && !has_incoming_flow.contains(n.id.as_str())
            })
            .collect();

        candidates.sort_by(|a, b| {
            a.position
                .y
                .total_cmp(&b.position.y)
                .then_with(|| a.position.x.total_cmp(&b.position.x))
                .then_with(|| a.id.cmp(&b.id))
        });

        candidates.first().map(|n| n.id.as_str())
    }
}

/// 任务状态机顶层共享变量声明（生成在主标签顶层，跨阶段 `Goto` 持久存活）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SharedVarDecl {
    /// 变量名
    pub name: String,
    /// 初始值或表达式
    pub init: ParamValue,
}

/// 独立监听器或嵌套监听器块（`CreateListener*` / `CreateEventListener*` 回调体）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListenerBlock {
    /// 监听器块唯一 ID
    pub id: String,
    /// `.code` 标签名
    pub name: String,
    /// 监听器创建原语类型
    pub kind: SpawnListenerKind,
    /// 事件名称（`EventListener` / `EventListenerLocal` 必填）
    #[serde(default)]
    pub event_name: Option<String>,
    /// 是否自动发射创建语句（顶层或父块初始化时生成）
    #[serde(default)]
    pub auto_spawn: bool,
    /// 若 `auto_spawn` 为真，保存句柄的变量名
    #[serde(default)]
    pub var_name: Option<String>,
    /// 命名参数提示列表
    #[serde(default)]
    pub params: Vec<String>,
    /// 监听器逻辑节点图
    #[serde(default)]
    pub body: BlockGraph,
}

/// 任务状态机内的阶段块（编译为嵌套在 `MissionFlow` 主标签下的子标签）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhaseBlock {
    /// 阶段块唯一 ID
    pub id: String,
    /// 子标签名称（如 `cp1`、`waitforbutton`）
    pub name: String,
    /// 命名参数提示列表
    #[serde(default)]
    pub params: Vec<String>,
    /// 阶段逻辑节点图
    #[serde(default)]
    pub body: BlockGraph,
    /// 阶段局部嵌套监听器（切换 `Goto` 时随阶段上下文自动清理）
    #[serde(default)]
    pub local_listeners: Vec<ListenerBlock>,
    /// 阶段局部嵌套函数/回调标签（如 `CreateGallery` 回调，不暴露到工程全局函数表）
    #[serde(default)]
    pub local_functions: Vec<FunctionBlock>,
}

/// 一等公民任务状态机容器（编译为顶层主线程及嵌套子阶段标签）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MissionFlow {
    /// 状态机唯一 ID
    pub id: String,
    /// 主入口标签名（如 `testmission`）
    pub name: String,
    /// 顶层接收主线程句柄的变量名（如 `testmission`）
    pub var_name: String,
    /// 是否在模块顶层自动生成 `var_name = CreateThread("name")`
    #[serde(default = "default_true")]
    pub auto_start: bool,
    /// 跨阶段持久存活的共享变量/对象初始化列表
    #[serde(default)]
    pub shared_vars: Vec<SharedVarDecl>,
    /// 主标签初始化流（`thread = _this` 之后、`Goto` 首阶段之前执行）
    #[serde(default)]
    pub init_body: BlockGraph,
    /// 绑定在状态机主标签作用域内的嵌套监听器（如场景切换重置监听器）
    #[serde(default)]
    pub local_listeners: Vec<ListenerBlock>,
    /// 嵌套子阶段列表（首个阶段为默认入口，或由 `init_body` 中的 `Goto` 跳转）
    #[serde(default)]
    pub phases: Vec<PhaseBlock>,
}

/// 独立可复用函数 / 通用回调标签（不自动生成 `CreateThread`，也不注入 `thread = _this`）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FunctionBlock {
    /// 函数块唯一 ID
    pub id: String,
    /// `.code` 标签名
    pub name: String,
    /// 命名参数提示列表
    #[serde(default)]
    pub params: Vec<String>,
    /// 函数体节点图
    #[serde(default)]
    pub body: BlockGraph,
}

/// 单个 `.code` 文件对应的 v3 模块级图模型
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct MissionModule {
    /// 模块唯一 ID
    pub id: String,
    /// 模块显示/文件名（不含 `.code` 扩展名或逻辑名）
    pub name: String,
    /// 模块顶层 0 缩进初始化执行流（无标签头）
    #[serde(default)]
    pub init: BlockGraph,
    /// 任务状态机列表
    #[serde(default)]
    pub flows: Vec<MissionFlow>,
    /// 独立可复用函数/通用回调标签列表
    #[serde(default)]
    pub functions: Vec<FunctionBlock>,
    /// 模块顶层独立监听器列表
    #[serde(default)]
    pub listeners: Vec<ListenerBlock>,
}
