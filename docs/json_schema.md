# CM2Editer JSON v3.0 权威 Schema 与 Tauri v2 IPC 契约

> **状态**：v3.0 权威契约（M1.7.4 定稿）。  
> **对应源码**：[src/serializer/v3.rs](file:///c:/Workshop/CODE/CM2Editer/src/serializer/v3.rs)、[src/graph/v3/](file:///c:/Workshop/CODE/CM2Editer/src/graph/v3/mod.rs)、[src/project_v3.rs](file:///c:/Workshop/CODE/CM2Editer/src/project_v3.rs)、[src/error.rs](file:///c:/Workshop/CODE/CM2Editer/src/error.rs)。  
> **兼容性红线**：本契约固定 `version: "3.0"`，严格**不兼容**已封存的 v1.x / v2.0 格式；读取非 `"3.0"` 文档时一律返回 `FlowError::VersionMismatch`。

---

## 1. 工程目录布局与 `.code` 手写保护

```text
MyMission/
├── meta.json                    # 对游戏加载器可选；含双形态 title/description 与 settings
├── main.code                    # 由主模块编译输出，或外部手写 .code（合并入全局命名空间）
├── common.code                  # 可选：公共函数/监听器模板模块
├── Images/                      # 可选：图片等静态资源（export 时原样保留）
└── .cm2editor/                  # 编辑器内部工程目录（*.code.json；export 时必须排除）
    ├── main.code.json           # 对应 main.code 的 GraphDocumentV3
    └── common.code.json         # 对应 common.code 的 GraphDocumentV3
```

### 1.1 `ProjectV3` 关键语义

- **`meta.json` 可选性与双形态本地化文本**：
  - 未包含 `meta.json` 的工程加载后 `meta == None`，保存时不会凭空生成 `meta.json`；
  - 存在时解析为 `MissionMetaV3`：
    - `title: Option<LocalizedText>`、`description: Option<LocalizedText>` 同时支持单字符串（`Plain(String)`，例如 `"My Mod"`）与多语言对象（`ByLang(BTreeMap<String, String>)`，例如 `{ "En": "...", "Sc": "..." }`）；
    - `settings: Vec<SettingV3>`（`#[serde(tag = "type", rename_all = "PascalCase")]` 含 6 种官方配置变体：`Label` / `Integer` / `Float` / `Boolean` / `String` / `Enum`，含 `name`、`title`、`minvalue`、`maxvalue`、`options`、`default` 及 `#[serde(flatten)] extra` 透传）；
    - `extra: BTreeMap<String, serde_json::Value>` 通过 `#[serde(flatten)]` 透传未知字段。
- **`code_text_dirty` 防覆盖红线**：
  - `open()` 对存在 `.code.json` 的每个合法模块独立执行“图编译输出与磁盘 `.code` 文本”对比（同工程内其他损坏模块不会屏蔽健康模块的外部修改检测）；若磁盘文件被外部手写修改，标记 `code_text_dirty = true`；
  - 对无 `.code.json` 的纯手写 `.code` 文件，仅载入原文与标注 `code_text_dirty = true`，**严禁**生成空 `.code.json` 或在保存时覆盖未图化的手写原文。
- **导出安全边界 (`export`)**：
  - 严格拒绝指向工作区内部的导出路径（lexical `.`/`..` 折叠 + 祖先规范化校验），防止自覆盖或删除源码；
  - 导出时拷贝工程 `.code` 与 `Images/` 等资源，**自动排除 `.cm2editor/`**。

---

## 2. 单文件图文档 `GraphDocumentV3`

每个 `.cm2editor/<stem>.code.json` 对应一个 `GraphDocumentV3`：

```json
{
  "version": "3.0",
  "module": { ... },
  "meta": { "suite": "snapshot4_wait_macro" },
  "viewport": { "x": 80.0, "y": 40.0, "zoom": 1.0 }
}
```

| 字段 | Rust 类型 | 说明 |
|---|---|---|
| `version` | `String` | 固定为 `"3.0"`（`GRAPH_VERSION_V3`）；缺失或为其他版本返回 `FlowError::VersionMismatch` |
| `module` | `MissionModule` | 模块核心 AST/图结构 |
| `meta` | `serde_json::Value` | 透传扩展元数据（默认 `{}`，不参与编译与校验） |
| `viewport` | `ViewportV3` | 画布视口 `{ x: f32, y: f32, zoom: f32 }`（默认 `{ x: 0.0, y: 0.0, zoom: 1.0 }`） |

---

## 3. 模块与执行容器 (`MissionModule`)

`MissionModule` 与 `.code` 官方脚本结构严格一一对应：

```json
{
  "id": "mod_wait_macro",
  "name": "main",
  "init": { "nodes": [], "edges": [] },
  "flows": [ ... ],
  "functions": [ ... ],
  "listeners": [ ... ]
}
```

| 容器 | 关键字段 | 编译期 `.code` 语义 |
|---|---|---|
| `MissionModule` | `id`, `name`, `init: BlockGraph`, `flows`, `functions`, `listeners` | `init` 编译为 0 缩进顶层语句；`flows` 生成 `var_name = CreateThread("name")`（若 `auto_start`）与状态机标签 |
| `MissionFlow` | `id`, `name`, `var_name`, `auto_start`, `shared_vars: Vec<SharedVarDecl>`, `init_body: BlockGraph`, `local_listeners: Vec<ListenerBlock>`, `phases: Vec<PhaseBlock>` | 主标签首行自动注入 `Local("thread", _this)`；每个 `shared_vars` 注入 `Local("<name>", init)`；若存在 `phases` 且 `init_body` 并非全分支 `thread.Goto`，前置默认首跳 `thread.Goto("<first_phase>")` |
| `SharedVarDecl` | `name: String`, `init: ParamValue` | 跨阶段共享变量声明（编译在主标签 `Local("thread", _this)` 之后、`init_body` 之前） |
| `PhaseBlock` | `id`, `name`, `params: Vec<String>`, `body: BlockGraph`, `local_listeners: Vec<ListenerBlock>`, `local_functions: Vec<FunctionBlock>` | 状态机阶段子标签；`local_functions` 作用域限定于当前阶段，**不**注入 `ProjectSymbolTable` 全局符号表 |
| `FunctionBlock` | `id`, `name`, `params: Vec<String>`, `body: BlockGraph` | 独立函数/通用回调标签，不生成 `CreateThread`，不注入 `Local("thread", _this)` |
| `ListenerBlock` | `id`, `name`, `kind: SpawnListenerKind`, `event_name: Option<String>`, `auto_spawn: bool`, `var_name: Option<String>`, `params: Vec<String>`, `body: BlockGraph` | 每帧监听器或事件监听器（`Listener` / `LocalListener` / `EventListener` / `EventListenerLocal`） |

---

## 4. `BlockGraph`、`Node`、`NodeKind` 与 `Edge`

### 4.1 `BlockGraph` 与 `Edge`

- `BlockGraph`：`{ "nodes": Vec<Node>, "edges": Vec<Edge> }`
- `Edge`：`{ "id": String, "kind": "Flow" | "Data", "from": { "node": String, "port": String }, "to": { "node": String, "port": String }, "waypoints": Vec<Vec2> }`
  - `Flow` 边连接控制流输出端口与下游节点的 `in_flow`；
  - `Data` 边连接上游数据输出端口与下游数据输入端口；也可直接在节点 `params` 中使用 `ParamValue::Ref`。

### 4.2 `Node`

| 字段 | 类型 | 说明 |
|---|---|---|
| `id` | `String` | 块内唯一节点 ID |
| `kind` | `NodeKind` | 极简核心原语标签枚举（`#[serde(tag = "kind")]`） |
| `position` | `Vec2` | `{ x: f32, y: f32 }` 画布坐标（不参与编译） |
| `result_var` | `Option<String>` | 可选绑定变量名（未设但在下游被引用时编译器生成临时变量） |
| `bind_local` | `bool` | 默认 `false`；为 `true` 且 `result_var` 非空时，流式调用编译为 `Local("<result_var>", expr)` 以阻断向上透写 |
| `params` | `BTreeMap<String, ParamValue>` | 按端口名有序存储的静态参数 / 变量点选 / 结构化表达式 / 逃生舱映射 |
| `label` | `Option<String>` | 可选节点画布显示标签 |

### 4.3 `NodeKind` 全集（`#[serde(tag = "kind")]`）

| `kind` 标签 | 额外字段 | 端口与语义 |
|---|---|---|
| `"If"` | `elseif_count: usize` | 输入 `cond` / `elseif_cond_<i>`；控制流输出 `out_true`、`elseif_<i>`、`out_false`、显式 `out_next` |
| `"While"` | — | 输入 `cond`；控制流输出 `out_body`、`out_next` |
| `"For"` | `var: String` | 输入 `iter`；控制流输出 `out_body`、`out_next` |
| `"Break"` | — | 仅 `in_flow`（必须在循环内，循环外产生 `BREAK_OUTSIDE_LOOP` 警告） |
| `"Return"` | `has_value: bool` | 可选输入 `value`，发射 `return` / `return expr` |
| `"Goto"` | `thread_expr: Option<String>`, `target_label: Option<String>` | `thread`、`label`、`args`、`params`；保留 `out_flow`（`Goto` 下一帧生效，不立刻中断当前块） |
| `"SetVar"` | `target: String`, `op: AssignOp` | `Assign` (`=`), `AddAssign` (`+=`), `SubAssign` (`-=`), `MulAssign` (`*=`), `DivAssign` (`/=`) |
| `"GlobalVar"` | `name: String`, `is_write: bool` | `Global("name"[, value])` |
| `"LocalVar"` | `name: String`, `is_write: bool` | `Local("name"[, value])` |
| `"ApiCall"` | `api_id: String` | 由 `ApiCatalog` 动态决定 `in_flow`/`out_flow` 与强类型端口、`ArgStyle` |
| `"MethodCall"` | `object_type: Option<String>`, `method: String` | 目标对象 `target` + 由 `ApiCatalog` 重载集动态解析的方法参数/输出 |
| `"SpawnThread"` | `target_label: Option<String>` | `CreateThread(...)` |
| `"SpawnListener"` | `listener_kind: SpawnListenerKind`, `target_label: Option<String>`, `event_name: Option<String>` | 创建并必须绑定句柄的监听器节点 |
| `"LiteralOrExpr"` | `value_type: PortType` | 纯数据常量/表达式供应节点 |
| `"StateQuery"` | `query: StateQueryKind` | `_state` 结构化查询（`StatePath` / `CheckCosplay` / `CheckAdultToy` / `CheckHandcuffs`） |
| `"Macro"` | `macro_id: String` | 编译期宏展开节点（M1.7 内置异步续接探针宏 `wait_seconds(seconds)`；仅限不含 `local_listeners` / `local_functions` 的阶段体或无阶段 `init_body`，禁止处于循环/函数/监听器、有阶段 `init_body` 或带局部标签的阶段中） |
| `"RawCode"` | `lines: Vec<String>` | 原样代码行逃生舱（禁止作为常规节点替代品滥用） |
| `"Comment"` | `text: String` | 画布注释节点（不参与校验拓扑与编译） |
| `"Group"` | `title: String`, `size: Vec2` | 画布分组框节点（不参与校验拓扑与编译） |

---

## 5. Tagged `ParamValue` 与结构化表达式 `ParamExpr`

为彻底消除 JSON 解析歧义，**禁止** `#[serde(untagged)]`；所有参数统一使用 `#[serde(tag = "kind", content = "value")]`：

| `kind` | `value` 负载 | 用途与校验行为 |
|---|---|---|
| `"Null"` | 无（省略 `value`） | `.code` 字面量 `null` |
| `"Literal"` | `ApiDefaultValue`（tagged：`Null` / `Bool` / `Number` / `String` / `Vec3` / `Quat` / `Color`） | 强类型常量字面量 |
| `"Ref"` | `{ "node": String, "port": String }` | 显式引用同图内上游节点输出端口 |
| `"Var"` | `String` | 中层积木：点选当前作用域变量（如 `"hud"`, `"timer"`, `"_timediff"`, `"_eventdata"`）。合法标识符未声明时仅产生 `Warning("UNDECLARED_VAR")`，已知类型不兼容则报 `Error("TYPE_MISMATCH")` |
| `"Op"` | `ParamExpr` | 中层积木：结构化单层/嵌套运算与属性/下标访问（详见 §5.1） |
| `"Expr"` | `String` | 专家内联 `.code` 表达式逃生舱；由 `expr_lexer` 校验（禁止 `#`、`{}`、`[1, 2]` 非法集合字面量、`.Destroy(`、多行与括号失配） |
| `"List"` | `Vec<ParamValue>` | 变长位置参数组 / 列表输入 |
| `"Map"` | `Vec<[String, ParamValue]>` | 顺序保真的命名键值对列表（`ExpandedNamedMap` 展开为 `k=v`） |

### 5.1 `ParamExpr`（`#[serde(tag = "op_kind")]`）

```json
{
  "kind": "Op",
  "value": {
    "op_kind": "Binary",
    "op": "Div",
    "left": { "kind": "Var", "value": "timer" },
    "right": { "kind": "Literal", "value": { "kind": "Number", "value": 2.5 } }
  }
}
```

- **`Unary`**：`{ op: Not | Plus | Neg, operand: ParamValue }`
- **`Binary`**：`{ op: Pow | Mul | Div | FloorDiv | Mod | Add | Sub | In | Lt | Le | Gt | Ge | Eq | Ne | And | Xor | Or | ShortAnd | ShortOr, left: ParamValue, right: ParamValue }`
- **`Member`**：`{ target: ParamValue, field: String }`（`List`/字典成员点访问）
- **`Index`**：`{ target: ParamValue, key: ParamValue }`（数组/字典下标访问 `target[key]`）

---

## 6. M2 Tauri v2 IPC 诊断与错误契约

所有后端命令返回值与诊断结构体均已实现 `Debug, Clone, PartialEq, Serialize, Deserialize`：

1. **非阻塞校验报告 `ValidationReport`**：
   - `issues: Vec<ValidationIssue>`
   - `ValidationIssue` 字段：
     - `severity: "Error" | "Warning"`（`ValidationSeverity`）
     - `code: String`（如 `"TYPE_MISMATCH"`, `"UNDECLARED_VAR"`, `"INVALID_INLINE_EXPR"`, `"ASYNC_MACRO_IN_LOOP"`, `"INVALID_ASYNC_MACRO_CONTEXT"`, `"DUPLICATE_TOP_LEVEL_LABEL"` 等）
     - `message: String`
     - `module_id: Option<String>`
     - `block_id: Option<String>`
     - `node_id: Option<String>`
     - `edge_id: Option<String>`
2. **IPC 命令错误 `FlowError`**：
   - 实现 `Serialize` / `Deserialize`（默认 externally-tagged 枚举：例如 `{"Validation": "..."}`、`{"VersionMismatch": {"file": "2.0", "supported": "3.0"}}`、`{"NodeNotFound": "n1"}`、`{"Io": "..."}`、`{"Json": "..."}`），前端可直接按枚举变体名与负载字段进行结构化错误映射与节点定位。
