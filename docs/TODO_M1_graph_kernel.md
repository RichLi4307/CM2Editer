# M1 阶段工程计划（v3 推倒重来）：图内核 + 声明式 API + `.code` AST 编译器

> **阶段定位**：M1 / 三阶段推倒重来第一阶段（前置：`e1f0dd0` 文档语义纠偏已完成；**Step 1–4（M1.1–M1.5）已完成**，Step 5 待实施）  
> **架构宣言**：**不适配基于过时理解设计的 v2.0 结构**。彻底废弃旧 `ContainerGraph`、`188` 变体硬编码 `NodeType`、双轨手写 `definitions.rs` + `method_registry.rs` 与字符串拼接式 `generator.rs`，直接启用 **`version: "3.0"`**。

---

## 1. 阶段目标与推倒重来边界

### 1.1 彻底推倒重写清单 vs 保留复用资产清单

| 类别 | 模块 / 文件 | 决策与理由 |
|---|---|---|
| **推倒重写** | `src/graph/` | 废除 `ContainerGraph` / `ThreadContainer` / `ListenerContainer` 与 188 变体 `NodeType`，重构为面向 `.code` 执行模型的 `MissionModule` + `~15` 个核心原语 `NodeKind` + 新 `GraphValidator` |
| **推倒重写** | `src/api/{definitions,method_registry,registry}.rs` | 废除 2,638 行手写节点定义与 608 行独立方法注册表，合并为单一声明式 `ApiCatalog`（以 `docs/documentation.html` 为唯一依据） |
| **推倒重写** | `src/serializer/json.rs` | 直接启用 JSON **`version: "3.0"`**，不保留 v1/v2 迁移包袱 |
| **推倒重写** | `src/code_gen/generator.rs` | 废除 3,251 行字符串拼接与非确定性 `find_join_node_many`，新建 `.code` AST + 权威发射器 + 声明式降级编译器 |
| **保留复用** | `assets/` | 保留思源黑体、7 个命名空间 JSON、坐标预设与 `assets/i18n/{zh,en,ja}.json` 领域数据资产（M2 由 Tauri IPC 暴露给 React 前端） |
| **参考留档** | `src/ui/`（旧 egui 界面与选择器） | M2 前端已选定 **Tauri v2 + React/TS + React Flow + CodeMirror 6**，旧 `src/ui/`（含 `theme.rs`、领域选择器等）仅作为交互逻辑与视觉参考，不再作为 v3 主框架依赖 |
| **保留复用** | `src/error.rs`、`src/settings.rs`、`src/code_gen/formatter.rs` | 保留错误类型、用户设置持久化与 Tab 缩进格式化器 |

### 1.2 M1 核心策略：纯后端内核先行（零 UI 耦合）

- M1 聚焦**抽象层 → 契约层 → 序列化 v3.0 → `.code` AST 编译器 → 多文件工程符号表**，在独立纯后端测试闭环下一次性做对并用黄金快照测试锁死，避免旧 `src/app.rs` 与 UI 面板的耦合拖累内核重构进度。
- **IPC 契约友好性**：M1 暴露的核心模型（`MissionModule`、`ApiCatalog`、`FlowError`、工程树/符号状态）全部保持 `serde::Serialize`/`Deserialize` 友好，便于 M2 直接作为 Tauri v2 `#[tauri::command]` 前后端通信契约。
- **M1 不做（Out of Scope）**：
  - 不适配 v2.0 JSON 或旧工程迁移；
  - 不搭建 Tauri v2 / React 前端（留 **M2**）；
  - 不实现高层任务宏积木的降级展开（留 **M3**，仅在 `NodeKind` 中预留 `Macro` 扩展位）。

---

## 2. 分模块详细工程任务（M1.1 – M1.6）

### M1.1 工程备份、模块边界与 v3 内核骨架 ✅

- **实施前准备**：
  - [x] 打 Git 备份标签 `backup/v2-final-before-v3`，完整封存当前 v2 代码与测试基准。
  - [x] 在过渡期采用增量并行挂载策略：在 `src/code_gen/` 新增 `ast.rs` 与 `emitter.rs` 并导出到 `mod.rs`，暂不破坏旧 v2 代码，保证每个 Step 可独立 `cargo test` 验证。
- **单向模块依赖约束（零循环依赖）**：
  ```text
  api_catalog（静态声明式官方 API 数据 + enums + namespace + coordinate）
       ↑
  graph（v3 MissionModule / MissionFlow / BlockGraph / NodeKind / ParamValue / GraphValidator）
       ↑
  code_gen（CodeAst + CodeEmitter + lower_module_to_ast） & serializer（JSON v3.0）
       ↑
  project（多 .code 文件工程管理 + 跨文件全局符号表）
  ```

### M1.2 `.code` AST 与权威发射器（`src/code_gen/ast.rs` + `src/code_gen/emitter.rs`）✅

先建完整 `.code` 语法树，从结构上杜绝非法语法（`[...]`/`{...}`/`//` 注释/乱加 `key=`/冗余 `_result = null`）：

1. [x] **语法树核心结构体（`src/code_gen/ast.rs`）**：
   - `CodeModule { pub stmts: Vec<CodeStmt> }`：支持顶层语句与顶层标签自由交替混排。
   - `CodeStmt`：
     - `Label(LabelDef)`：`LabelDef { pub name: String, pub body: Vec<CodeStmt> }`（支持递归嵌套子标签，如状态机检查点或线程方法 `t.Method()`）；
     - `Assign { pub target: CodeLValue, pub op: AssignOp, pub value: CodeExpr }`（`op` 支持 `=` / `+=` / `-=` / `*=` / `/=`；`CodeLValue` 支持变量名、成员链 `a.b`、下标 `a[k]`）；
     - `ExprStmt(CodeExpr)`；
     - `If { pub cond: CodeExpr, pub then_body: Vec<CodeStmt>, pub elseifs: Vec<(CodeExpr, Vec<CodeStmt>)>, pub else_body: Option<Vec<CodeStmt>> }`；
     - `While { pub cond: CodeExpr, pub body: Vec<CodeStmt> }`；
     - `For { pub var: String, pub iter: CodeExpr, pub body: Vec<CodeStmt> }`；
     - `Break`；
     - `Return(Option<CodeExpr>)`（发射 `return` 或 `return expr`）；
     - `RawLines(Vec<String>)`（原样按当前缩进输出，供 `RawCode` 使用）；
     - `Comment(String)`（发射 `# ...`）。
   - `CodeExpr`：
     - `Null`、`Bool(bool)`、`Number(f64)`、`String(String)`、`Ident(String)`；
     - `Member { base: Box<CodeExpr>, field: String }`、`Index { base: Box<CodeExpr>, key: Box<CodeExpr> }`；
     - `Unary { op: UnaryOp, expr: Box<CodeExpr> }`（负数自动保护为 `(-x)`，规避一元负号解析怪癖）；
     - `Binary { left: Box<CodeExpr>, op: BinaryOp, right: Box<CodeExpr> }`（完整覆盖 `**`、`//`、`%`、`in`、`&`/`^`/`|`、`&&`/`||` 等 14 级官方运算符）；
     - `Call { func: String, args: Vec<CallArg> }`、`MethodCall { target: Box<CodeExpr>, method: String, args: Vec<CallArg> }`；
     - `CreateList(Vec<CallArg>)`、`Vector { x, y, z }`、`Quaternion { rx, ry, rz, rw }`、`Color { r, g, b, a }`、`Range { start, stop, step }`；
     - `RawExpr(String)`（供 `ParamValue::Expr` 原样发射）。
   - `CallArg`：`Positional(CodeExpr)` | `Named(String, CodeExpr)`。
2. [x] **权威发射器 `CodeEmitter`（`src/code_gen/emitter.rs`，基于 `CodeFormatter`）**：
   - 严格使用单个 Tab（`\t`）缩进；仅标签名后加 `:`，`if`/`elseif`/`else`/`while`/`for` 后不加冒号；
   - 注释仅输出 `#`；字符串字面量强制转义 `\"` / `\\` / `\n`；
   - 不在标签末尾强行追加 `_result = null`；`if`/`while` 默认不加多余外层括号（符合官方性能建议）。

### M1.3 单一声明式 `ApiCatalog`（替代 `definitions.rs` + `method_registry.rs`）✅

以 `docs/documentation.html`（及 `docs/kb/` 纠偏后正文）为唯一权威，建立唯一数据源 `src/api/catalog/`（`{mod,types,global,game,objects}.rs`）：

1. [x] **核心元数据模型（`src/api/catalog/types.rs`）**：
   - `ApiEntry`：`id`、`code_name`、`entry_kind`（`GlobalFunc` | `GameFunc` | `MathFunc` | `StringFileFunc` | `Constructor` | `Method(String)` | `GlobalState`）、`scene_category`、`params: Vec<ApiParamSpec>`、`outputs: Vec<ApiPortSpec>`（携带 `object_type: Option<String>`）、`is_flow: bool`（纯数据表达式如 `Sin`/`GetTime`/`_state` 可直接作为内联值）。
   - `ApiParamSpec`：`name`、`param_type`（`Number`/`String`/`Boolean`/`List`/`Object`/`Vector`/`Quaternion`/`Color`/`Enum`/`Namespace`/`Any`）、`arg_style: ArgStyle`、`required: bool`、`default: Option<ApiDefaultValue>`、`omit_if_default: bool`、`enum_id: Option<String>`、`object_type: Option<String>`。
   - `ArgStyle`：
     - `Positional`（位置参数，进 `_args`）
     - `Named(String)`（强制输出 `code_name=expr`）
     - `VariadicPositional`（变长位置参数，如 `CreateList`/`Format`/`Min`/`Max`）
     - `ExpandedNamedMap`（把参数映射展开为多对 `k=v`，如 `Goto`/`CreateThread`/`CreateListener` 透传参数）
2. [x] **全量纠偏并收录官方签名（`global.rs` + `game.rs` + `objects.rs`）**：
   - 覆盖全部 9 个 `GlobalState`、官方全局函数、游戏函数、图形/音频/数学/向量/字符串/文件函数、对象构造函数，以及 `Common` + 全部 18 类官方对象方法；
   - **彻底清除** `.Destroy()` 与 25+ 个捏造/错名方法；
   - **修复全部已知签名错配**：~80+ 个 B 类函数改标 `Positional`；`CreateMessengerChat`（`Title` 位置 + `icontext`/`icontextcolor`/`iconcolor`/`iconfilename` 全小写）；`DropItem` / `PlaySoundEffect` / `CreateInteractArea`（`x/y/z`）；`List.Insert`/`Remove`（命名 `index`/`count`）；`NPC.Warp`/`AddWaypoint`/读写属性方法；`_settings`/`GetMods` 输出标为 `ApiParamType::List`（`object_type: "List"`）；`GetImageReference` 纠正为 `String`；`CreateEventListener*` 描述修正 `_eventdata`/`_eventname`；`ADULT_TOYS` 11 项含 `PistonFuta`。

### M1.4 v3 图抽象模型与验证器（`src/graph/v3/`）✅

1. [x] **模块级结构 `MissionModule`（对应单个 `.code` 文件）**：
   - `pub init: BlockGraph`：模块顶层初始化流（无标签头、0 缩进，可放 `Global(...)`、共享 `CreateArea`/数据表、`CreateThread` 启动等）；
   - `pub flows: Vec<MissionFlow>`：**一等公民任务状态机**：
     - 字段：`id`、`name`、`var_name`、`auto_start: bool`、`shared_vars: Vec<SharedVarDecl>`（任务级变量/对象初始化，生成在主标签顶层，跨阶段 `Goto` 持久存活）、`init_body: BlockGraph`、`local_listeners: Vec<ListenerBlock>`、`phases: Vec<PhaseBlock>`（阶段块，编译为缩进嵌套在 `MissionFlow` 主标签下的子标签，支持可选 `local_listeners`，切换 `Goto` 时自动清理上一阶段局部变量/区域/监听器）；
   - `pub functions: Vec<FunctionBlock>`：独立可复用函数 / 通用回调标签（含命名参数提示 `params: Vec<String>`，可被 `CallFunction`、`CreateThread` 或跨文件复用 `CreateListener` 引用；**不自动生成 `CreateThread`，也不生成 `thread = _this`**）；
   - `pub listeners: Vec<ListenerBlock>`：独立监听器 / 事件监听器（`kind`: `Listener` | `LocalListener` | `EventListener` | `EventListenerLocal`，含 `event_name: Option<String>`、`auto_spawn: bool`、`var_name: Option<String>`）。
2. [x] **极简 `NodeKind`（冻结底层节点膨胀，19 个精简原语）**：
   - **控制流（6）**：`If`（带 `out_true`、`elseif_*`、`out_false` 与**显式 `out_next`**，彻底无需后支配树）、`While`、`For`、`Break`、`Return`、`Goto`（保留 `out_flow`，体现 `.code` 非终结语义）；
   - **变量（3）**：`SetVar`（支持 `=`/`+=`/`-=`/`*=`/`/=` 及成员/下标左值）、`GlobalVar`（`Global("k", v)`）、`LocalVar`（`Local("k", v)`）；
   - **声明式调用（2）**：`ApiCall { api_id: String }`、`MethodCall { object_type: Option<String>, method: String }`（端口与参数均由 `ApiCatalog` 动态驱动）；
   - **并发与对象（2）**：`SpawnThread`、`SpawnListener`（支持静态引用或动态表达式目标，可在 `If` 分支内条件创建并输出句柄用于赋值/返回/置 `null`）；
   - **逃生舱与查询（3）**：`RawCode`（多行原生 `.code` 块）、`StateQuery`（状态/装备/服装/手铐查询语法糖，明确区分 `StatePath` / `CheckCosplay(Wearing|Owned)` / `CheckAdultToy` / `CheckHandcuffs`）、`LiteralOrExpr`（辅助构造）；
   - **扩展与辅助（3）**：`Macro { macro_id: String }`（M3 预留）、`Comment`、`Group`。
3. [x] **统一 Tagged `ParamValue`**：
   - `#[serde(tag = "kind", content = "value")]`：`Null` | `Ref { node, port }`（Data 连线引用）| `Expr(String)`（**内联 `.code` 表达式逃生舱**）| `Literal(ApiDefaultValue)` | `List` | `Map`。
4. [x] **全新 `GraphValidator`（`src/graph/v3/validation.rs`）**：
   - 修复入口节点 `entry_node_id()`：允许所有带任意 `Flow` 端口（入或出）的非辅助节点作为入口（覆盖单 `Return` / `Break` / `Goto`）；
   - 强制 `.code` 合法标识符校验 `is_valid_code_ident`（`^[A-Za-z_][A-Za-z0-9_]*$`，排除 11 个保留字/常量）；
   - 按真实词法作用域校验标签名唯一性（顶层/函数/主线程入口全局唯一；不同 `MissionFlow` 内部允许同名子阶段，如 `MessengerExample` 的多处 `waitforbutton`）；
   - 结构化双向 Kahn 环检测（分别覆盖 Flow 与 Data 子图及无 `out_flow` 终止节点）与 `EventListener*` 的 `event_name` 非空校验；
   - 吸收 M1.3 红队复检备忘：端口类型兼容规则允许 `List` ↔ `Vector`/`Quaternion`/`Color` 双向互通；
   - 提供 `ProjectSymbolTable` 与 `validate_project` 多文件符号表校验入口，支持跨 `.code` 文件引用校验与重名拦截。

### M1.5 编译器核心（`MissionModule` → `CodeAst` → `.code`，`src/code_gen/lower.rs`）✅

- [x] 完整编译管线：`GraphValidator::validate_*` → `lower_module_to_ast(&module, &catalog) -> Result<CodeModule>` → `CodeEmitter::emit(&ast) -> String`（导出 `compile_module` 与 `compile_module_with_symbols`）。
- [x] **关键编译规则**：
  - `init` 块按 0 缩进发射到模块顶部；
  - `MissionFlow` 发射为顶层 `var_name = CreateThread("flow_name")`（若 `auto_start`）+ 外层 `flow_name:`（写入 `Local("thread", _this)`、`Local(...)` 共享变量与主标签级 `auto_spawn` 监听器 + `init_body` 并非全分支必跳当前线程时先置默认首阶段 `Goto` 再发射 `init_body`，避免同帧覆写条件跳转）+ 嵌套监听器标签体 + 缩进嵌套的各个 `PhaseBlock` 子标签；
  - `functions` 与独立 `listeners` 发射为不带 `thread = _this` 的标签体（避免向上透写污染外层 `thread`）；
  - `ApiCall` / `MethodCall` / `SpawnThread` / `SpawnListener` 全部经由单一声明式发射器严格按 `params` 声明顺序生成 `CallArg::Positional` 与 `CallArg::Named`（支持 `omit_if_default` 省略、可选位置参数不补 `null` 与 `MethodCall` 重载消歧）；
  - `If` 依次发射 `then_body` / `elseifs` / `else_body`，随后顺序跟进 `out_next`；`Goto` 发射 `{thread_expr}.Goto(...)` 后继续跟进 `out_flow`；
  - `ParamValue::Expr` 包装为 `CodeExpr::RawExpr`，`RawCode` 包装为 `CodeStmt::RawLines`，`StateQuery` 降级为 `_state.*` 原生表达式。

### M1.6 v3.0 序列化、工程管理与黄金快照测试 ✅

- [x] `src/serializer/v3.rs`（导出至 `src/serializer/mod.rs`）：实现 `GraphDocumentV3`（`version: "3.0"`）与 `ViewportV3` 序列化/反序列化，严守 `serializer` 不依赖 `api` 边界，拒绝 `1.0` / `2.0` / 缺失 `version` 等旧版格式并返回 `FlowError::VersionMismatch`。
- [x] `src/project_v3.rs`（导出至 `src/lib.rs`）：实现 `ProjectV3` 与 `CodeModuleFile`，支持可选 `meta.json`（兼容无 `meta.json` 的外部 CM2 工程并保留 `code_text_dirty` 原文）、多 `.code` 文件管理、跨文件 `ProjectSymbolTable` 汇总校验与纯净导出（排除 `.cm2editor/`）。
- [x] **黄金快照集成测试（`tests/v3_golden_snapshots.rs` + `tests/fixtures/v3_golden/`）**：编写 4 组落盘成对夹具（`snapshot1_test_mission/{common,main}.{v3.json,golden.code}`、`snapshot2_messenger/main.{v3.json,golden.code}`、`snapshot3_hud_state/main.{v3.json,golden.code}`）与 5 组端到端集成测试，全部走完整管线（`读取 JSON v3.0 -> 反序列化 -> 工程级校验 -> 编译 .code -> 精确比对 .golden.code + JSON 无损往返`），覆盖双文件无 `meta.json` `Test` 模组、`MessengerExample`（含 `SetButtons(CreateList(...))` / 无参 `SetButtons()` / `CreateGallery` 回调 `return` / `Goto` 后 `out_flow` 清理）与多面板 HUD + `Global` 顶层 init + 顶层 `EventListener` + 4 种 `StateQuery` + 3 行 `RawCode`，并合并清零 **P2-1**（`Thread` 内置方法必填检查）、**P2-2**（`StatePath` 下标路径 `NPCs[0].SeesPlayer`）、**P2-3**（`MessengerChat.SetButtons()` 无参清空重载）。

---

## 3. 建议实施顺序（5 个可独立验收的 Commit 批次）

| 批次 | 内容 | 独立验收点 |
|---|---|---|
| **Step 1** | M1.1 + M1.2 | ✅ 已完成 — 打 v2 备份 tag `backup/v2-final-before-v3`；`CodeAst` + `CodeEmitter` 完成，15 项新增单测 + 全仓 213 lib + 9 integration 全部通过 |
| **Step 2** | M1.3 | ✅ 已完成 — `ApiCatalog` 声明式库完成（`src/api/catalog/`），对齐官方 `docs/documentation.html` 全部核心函数、9 个全局状态与 `Common` + 18 类官方对象方法（含 P0/P1/P2 红队修复），11 项新增单测 + 全仓 228 lib + 9 integration 全部通过 |
| **Step 3** | M1.4 | ✅ 已完成（含两轮红队审计 P0/P1 + P2-1/P2-2 清零） — `MissionModule` / `NodeKind` / Tagged `ParamValue` / 结构化 `GraphValidator` / `ProjectSymbolTable` 完成（`src/graph/v3/`），19 项单测 |
| **Step 4** | M1.5 | ✅ 已完成（含两轮红队审计 P0/P1 清零） — `lower_module_to_ast` / `compile_module` / `compile_module_with_symbols` 编译器核心完成（`src/code_gen/lower.rs`），12 项单测 |
| **Step 5** | M1.6 | ✅ 已完成 — JSON v3.0 往返（`src/serializer/v3.rs`）、`ProjectV3` 工程管理（`src/project_v3.rs`）、`tests/fixtures/v3_golden/` 4 组成对黄金夹具与 5 组端到端管线测试（`tests/v3_golden_snapshots.rs`），并清零 **P2-1 / P2-2 / P2-3**；全仓 **264 lib + 14 integration** 全部通过、`cargo clippy` 0 warnings |

---

## 4. 验收门槛

- v3 纯后端测试集（`CodeAst`、`CodeEmitter`、`ApiCatalog`、`GraphValidator`、`lower_module_to_ast`、JSON v3.0、黄金快照）100% 通过；
- `cargo clippy --lib` 0 warnings，严格遵守禁止 `unwrap()` / `expect()` / `unsafe` 规范；
- 导出的 `.code` 样本经核查零非法语法（无 `[...]`/`{...}`/`//` 注释/乱加 `key=`/捏造方法/悬空 Listener）。
