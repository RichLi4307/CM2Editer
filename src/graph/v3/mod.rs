//! v3 纯后端图内核：面向 `.code` 执行模型的 `MissionModule`、极简 `NodeKind` 与结构化验证器

pub mod edge;
pub mod module;
pub mod node;
pub mod validation;
pub mod value;

pub use edge::{Edge, EdgeEndpoint, EdgeKind};
pub use module::{
    BlockGraph, FunctionBlock, ListenerBlock, MissionFlow, MissionModule, PhaseBlock,
    SharedVarDecl,
};
pub use node::{
    AssignOp, CosplayCheckMode, Node, NodeKind, PortSpec, SpawnListenerKind, StateQueryKind,
};
pub use validation::{
    GraphValidator, ProjectSymbolTable, ValidationIssue, ValidationReport, ValidationSeverity,
    is_valid_code_ident, select_best_method_overload,
};
pub use value::{ParamValue, PortType, Vec2};
