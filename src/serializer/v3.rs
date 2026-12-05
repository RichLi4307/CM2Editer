//! v3.0 JSON 图文档序列化与反序列化（严格拒绝 v1/v2 等不兼容旧格式）

use crate::error::{FlowError, Result};
use crate::graph::v3::MissionModule;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// v3 图文档 JSON 格式版本号
pub const GRAPH_VERSION_V3: &str = "3.0";

fn default_zoom() -> f32 {
    1.0
}

fn default_meta() -> Value {
    Value::Object(serde_json::Map::new())
}

/// v3 画布视口状态（仅用于 UI 视图还原，不影响后端编译结果）
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewportV3 {
    /// 视口 X 偏移
    #[serde(default)]
    pub x: f32,
    /// 视口 Y 偏移
    #[serde(default)]
    pub y: f32,
    /// 画布缩放倍率
    #[serde(default = "default_zoom")]
    pub zoom: f32,
}

impl Default for ViewportV3 {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
        }
    }
}

/// 对应单个 `.code` 文件的 v3.0 图持久化文档
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphDocumentV3 {
    /// 文档版本，始终为 [`GRAPH_VERSION_V3`]（`"3.0"`）
    pub version: String,
    /// 模块级节点图核心数据
    pub module: MissionModule,
    /// 透传元数据（不参与逻辑验证与代码生成）
    #[serde(default = "default_meta")]
    pub meta: Value,
    /// 画布视口状态
    #[serde(default)]
    pub viewport: ViewportV3,
}

#[derive(Deserialize)]
struct VersionProbe {
    #[serde(default)]
    version: Option<String>,
}

#[derive(Serialize)]
struct GraphDocumentV3WriteRef<'a> {
    version: &'static str,
    module: &'a MissionModule,
    meta: &'a Value,
    viewport: ViewportV3,
}

impl GraphDocumentV3 {
    /// 使用指定 [`MissionModule`] 创建带默认 `meta` 与视口的 v3.0 文档
    pub fn new(module: MissionModule) -> Self {
        Self {
            version: GRAPH_VERSION_V3.to_string(),
            module,
            meta: default_meta(),
            viewport: ViewportV3::default(),
        }
    }

    /// 使用完整字段创建 v3.0 文档
    pub fn with_meta_and_viewport(
        module: MissionModule,
        meta: Value,
        viewport: ViewportV3,
    ) -> Self {
        Self {
            version: GRAPH_VERSION_V3.to_string(),
            module,
            meta,
            viewport,
        }
    }

    /// 消费文档并返回内部 [`MissionModule`]
    pub fn into_module(self) -> MissionModule {
        self.module
    }

    /// 序列化为紧凑 JSON 字符串（始终写入 `version: "3.0"`）
    pub fn to_json(&self) -> Result<String> {
        let wire = GraphDocumentV3WriteRef {
            version: GRAPH_VERSION_V3,
            module: &self.module,
            meta: &self.meta,
            viewport: self.viewport,
        };
        serde_json::to_string(&wire).map_err(FlowError::from)
    }

    /// 序列化为格式化（Pretty）JSON 字符串（始终写入 `version: "3.0"`）
    pub fn to_json_pretty(&self) -> Result<String> {
        let wire = GraphDocumentV3WriteRef {
            version: GRAPH_VERSION_V3,
            module: &self.module,
            meta: &self.meta,
            viewport: self.viewport,
        };
        serde_json::to_string_pretty(&wire).map_err(FlowError::from)
    }

    /// 从 JSON 字符串反序列化 v3.0 文档
    ///
    /// 拒绝所有非 `"3.0"` 版本（如 `"1.0"`、`"2.0"` 或缺失 `version` 字段）的旧版文档，
    /// 返回明确的 [`FlowError::VersionMismatch`] 错误提示。
    pub fn from_json(json: &str) -> Result<Self> {
        let probe: VersionProbe = serde_json::from_str(json).map_err(FlowError::from)?;
        let file_version = probe.version.unwrap_or_else(|| "<missing>".to_string());
        if file_version != GRAPH_VERSION_V3 {
            return Err(FlowError::VersionMismatch {
                file: file_version,
                supported: GRAPH_VERSION_V3.to_string(),
            });
        }
        let doc: Self = serde_json::from_str(json).map_err(FlowError::from)?;
        Ok(doc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::catalog::ApiDefaultValue;
    use crate::graph::v3::{
        AssignOp, BlockGraph, Edge, FunctionBlock, ListenerBlock, MissionFlow, Node, NodeKind,
        ParamValue, PhaseBlock, SharedVarDecl, SpawnListenerKind, Vec2,
    };

    fn sample_v3_module() -> MissionModule {
        let mut init = BlockGraph::new();
        let mut n_log = Node::new(
            "n_log",
            NodeKind::ApiCall {
                api_id: "log".to_string(),
            },
        );
        n_log
            .params
            .insert("output".to_string(), ParamValue::string("boot"));
        let _ = init.add_node(n_log);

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
        n_goto.position = Vec2::new(160.0, 20.0);
        let _ = cp1_body.add_node(n_set);
        let _ = cp1_body.add_node(n_goto);
        let _ = cp1_body.add_edge(Edge::flow("ef1", "n_set", "out_flow", "n_goto", "in_flow"));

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
                    init: ParamValue::Literal(ApiDefaultValue::Number(0.0)),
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
                    body: BlockGraph::new(),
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
                        body: BlockGraph::new(),
                        local_listeners: vec![],
                        local_functions: vec![],
                    },
                ],
            }],
            functions: vec![FunctionBlock {
                id: "fn_cb".to_string(),
                name: "helper_cb".to_string(),
                params: vec!["data".to_string()],
                body: BlockGraph::new(),
            }],
            listeners: vec![],
        }
    }

    #[test]
    fn test_v3_json_roundtrip_preserves_module_meta_and_viewport() {
        let meta = serde_json::json!({ "author": "CM2", "tags": ["test"] });
        let viewport = ViewportV3 {
            x: 120.5,
            y: -45.0,
            zoom: 1.25,
        };
        let doc = GraphDocumentV3::with_meta_and_viewport(
            sample_v3_module(),
            meta.clone(),
            viewport,
        );

        let Ok(pretty) = doc.to_json_pretty() else {
            panic!("to_json_pretty failed");
        };
        let Ok(decoded) = GraphDocumentV3::from_json(&pretty) else {
            panic!("from_json failed");
        };
        assert_eq!(decoded.version, GRAPH_VERSION_V3);
        assert_eq!(decoded.meta, meta);
        assert_eq!(decoded.viewport, viewport);
        assert_eq!(decoded.module, doc.module);

        let Ok(compact) = doc.to_json() else {
            panic!("to_json failed");
        };
        assert!(compact.contains("\"version\":\"3.0\""));
    }

    #[test]
    fn test_v3_from_json_rejects_legacy_or_missing_versions() {
        for (raw, expected_file_ver) in [
            (r#"{"version":"2.0","graph":{}}"#, "2.0"),
            (r#"{"version":"1.0","nodes":[]}"#, "1.0"),
            (r#"{"nodes":[],"edges":[]}"#, "<missing>"),
        ] {
            match GraphDocumentV3::from_json(raw) {
                Err(FlowError::VersionMismatch { file, supported }) => {
                    assert_eq!(file, expected_file_ver);
                    assert_eq!(supported, GRAPH_VERSION_V3);
                }
                other => panic!(
                    "expected VersionMismatch for `{expected_file_ver}`, got: {other:?}"
                ),
            }
        }
    }
}
