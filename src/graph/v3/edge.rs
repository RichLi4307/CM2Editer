//! v3 图内核边与端点定义

use super::value::Vec2;
use serde::{Deserialize, Serialize};

/// 边的连接类别
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EdgeKind {
    /// 控制流执行顺序边（仅在同一块内部有效）
    Flow,
    /// 数据传递依赖边
    Data,
}

/// 边端点引用（节点 ID + 端口 ID）
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EdgeEndpoint {
    /// 目标或源节点 ID
    pub node: String,
    /// 目标或源端口 ID
    pub port: String,
}

impl EdgeEndpoint {
    /// 构造一个边端点
    pub fn new(node: &str, port: &str) -> Self {
        Self {
            node: node.to_string(),
            port: port.to_string(),
        }
    }
}

/// 图中的单条有向连接边
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    /// 边唯一 ID
    pub id: String,
    /// 边类别（`Flow` 或 `Data`）
    pub kind: EdgeKind,
    /// 源输出端点
    pub from: EdgeEndpoint,
    /// 目标输入端点
    pub to: EdgeEndpoint,
    /// 可选画布折线控制点
    #[serde(default)]
    pub waypoints: Vec<Vec2>,
}

impl Edge {
    /// 构造一条控制流边
    pub fn flow(id: &str, from_node: &str, from_port: &str, to_node: &str, to_port: &str) -> Self {
        Self {
            id: id.to_string(),
            kind: EdgeKind::Flow,
            from: EdgeEndpoint::new(from_node, from_port),
            to: EdgeEndpoint::new(to_node, to_port),
            waypoints: Vec::new(),
        }
    }

    /// 构造一条数据依赖边
    pub fn data(id: &str, from_node: &str, from_port: &str, to_node: &str, to_port: &str) -> Self {
        Self {
            id: id.to_string(),
            kind: EdgeKind::Data,
            from: EdgeEndpoint::new(from_node, from_port),
            to: EdgeEndpoint::new(to_node, to_port),
            waypoints: Vec::new(),
        }
    }
}
