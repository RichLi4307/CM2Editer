# M1 阶段工程计划：图内核止血 + 逃生舱

> **阶段定位**：M1 / 三阶段重构第一阶段（前置：`e1f0dd0` 文档语义纠偏已完成；本计划**暂未实施**）  
> **前置依据**：2026-11-30 `.code` 语言规范审计与红队三方审查结论  
> **目标状态**：图抽象层与验证器同构于 `.code` 真实执行模型，消除结构性 Bug 与表达力瓶颈，为 M2 编译器修复打底。

---

## 1. 阶段目标与架构原则

经红队从 **`.code` 表达力上限**、**非程序员新手 UX** 与 **VPL 编译器复杂度** 三个维度交叉压力测试后，本阶段确立以下三条硬性边界：

1. **不做递归嵌套容器树**：保留扁平 3 区容器（`top_level` + `functions` + `threads`），避免 `SelectedContainer` / `Command` / `overview` / JSON Schema 连锁重写，也不把 `.code` 的词法作用域套娃直接暴露给用户。
2. **不写后支配树 `src/graph/cfg.rs`**：为 `If` 增加显式 `out_next`（分支结束后继续流）端口，与 `While`/`For` 统一结构化端口模型，直接删除非确定性的 `find_join_node_many`，用零图论算法实现 100% 确定性分支汇合。
3. **打通 100% `.code` 表达力的两道逃生舱**：引入 `ParamValue::Expr(String)`（内联表达式）与 `NodeType::RawCode`（原生 `.code` 片段节点），绝不强迫用户用几十个原子节点连线拼四则运算、成员读写或列表算法。

### 本阶段不做（Out of Scope）

- 不做全量 B 类节点 `ArgStyle`（位置/命名/可变参数）声明式签名重构（留 **M2**）；
- 不做 `src/api/method_registry.rs` 全面重写与 `CallMethod` 参数改名（留 **M2**）；
- 不做 `format_literal` 全面重写及 `CheckCosplay`/`CheckEquipment`/`Return` 等非 M1 范围的 P0 生成修复（留 **M2**）；
- 不做 `Wait`/`WaitForEvent`/`ForeachNode` 的高层宏展开降级编译（留 **M3**）；
- 不做大型 UI 视觉改版或吸附式窗口重构（本阶段仅做承载新容器、`Expr` 与 `RawCode` 的最小适配）。

---

## 2. 分模块详细工程任务（M1.1 – M1.7）

### M1.1 图容器扁平三区扩展与 `EventListener` 支持

- **涉及文件**：`src/graph/container.rs`、`src/serializer/json.rs`
- **具体改动**：
  1. **`ContainerGraph` 新增顶层与函数区**：
     - 新增 `#[serde(default)] pub top_level: Option<LabelContainer>`：表示模块加载时顺序执行的顶层初始化块（不生成 `label:` 头、0 缩进）。
     - 新增 `#[serde(default)] pub functions: Vec<LabelContainer>`：表示独立可复用函数/通用回调标签（不自动生成顶层 `CreateThread`，标签体内不插入 `thread = _this`）。
     - 保留 `pub threads: Vec<ThreadContainer>` 表达并发线程状态机，所有新字段带 `#[serde(default)]`，保持对现有 `version: "2.0"` JSON 夹具的反序列化兼容。
  2. **`ListenerKind` 与 `ListenerContainer` 扩展**：
     - `ListenerKind` 扩展为：`Listener`、`LocalListener`、`EventListener`、`EventListenerLocal`。
     - `ListenerContainer` 新增 `#[serde(default)] pub event_name: Option<String>`（仅当 `kind` 为 `EventListener` / `EventListenerLocal` 时使用）。
  3. **修复非法与重名默认命名生成**：
     - `ContainerGraph::unique_listener_name`：将 `format!("Listener {}", i)`（含空格非法标识符）改为 `format!("listener_{}", i)`（并校验在全图或当前作用域唯一）。
     - `ContainerGraph::unique_label_name`：不再对每个新线程都默认命名为 `"main"`；改为跨 `ContainerGraph`（`threads` + `functions`）查重（例如首线程首标签可用 `"main"`，后续线程自动生成 `"thread_{idx}_main"` / `"label_{k}"`），防止多线程平铺生成重复 `main:`。
  4. **容器操作方法**：
     - `ContainerGraph` 新增 `ensure_top_level` / `remove_top_level`、`add_function` / `delete_function`、`add_event_listener`，并更新 `find_node_location` 与 `all_label_names` 遍历范围以覆盖 `top_level`、`functions`、`threads.labels` 与 `threads.listeners`。

### M1.2 修复 `entry_node_id()` 与图验证器 `GraphValidator`

- **涉及文件**：`src/graph/container.rs`、`src/graph/validation.rs`
- **具体改动**：
  1. **修复 `LabelContainer::entry_node_id()`**：
     - 原条件 `n.outputs.iter().any(|p| p.port_type == PortType::Flow)` 会漏掉没有 `out_flow` 的 `Return` / `Break` 节点（导致仅含单个 `Return` 的函数标签返回 `None` 并生成空函数体）。
     - 改为：候选节点必须满足「拥有任意 `PortType::Flow` 端口（`inputs` 或 `outputs`）**且** `node_type` 不属于编辑期辅助节点（`Meta | Comment | Group`）」，再按「无 `in_flow` 入边优先 → `position.x` 升序 → `position.y` 升序」稳定选取。
  2. **新增 `.code` 合法标识符校验**：
     - 在 `validation.rs` 新增 `is_valid_code_ident(name: &str) -> bool`（要求非空且匹配 `^[A-Za-z_][A-Za-z0-9_]*$`，并排除控制流保留字如 `if`/`elseif`/`else`/`while`/`for`/`in`/`break`/`return`/`true`/`false`/`null`）。
     - 对 `ThreadContainer.variable_name`、`LabelContainer.name`、`ListenerContainer.variable_name`、`ListenerContainer.inner.name`、`functions[i].name` 执行校验（`top_level` 无标签头，豁免标签名校验）。
  3. **升级标签命名唯一性校验**：
     - 校验平铺顶层命名空间（`functions`、所有 `ThreadContainer.labels`、所有 `ThreadContainer.listeners` 的标签名）全局唯一，防止生成重复 `name:` 标签定义。
     - 当 `ListenerKind` 为 `EventListener` / `EventListenerLocal` 时，校验 `event_name` 存在且非空字符串。
  4. **修复 `check_no_cycles` 计数漏算与更新容器遍历**：
     - 将所有参与 Flow（拥有任意 `PortType::Flow` 输入或输出端口）的节点都纳入 `check_no_cycles` 的 Kahn 拓扑统计，消除无 `out_flow` 终止节点的漏算风险；明确结构化循环契约（禁止手动回边成环，循环由 `While`/`For` 节点自身表达）。
     - `GraphValidator::validate` 与 `collect_errors` 同步校验 `top_level` 与 `functions`。

### M1.3 控制流显式结构化：`If` 新增 `out_next` 并删除 `find_join_node_many`

- **涉及文件**：`src/api/definitions.rs`、`src/code_gen/generator.rs`、`assets/i18n/{zh,en,ja}.json`
- **具体改动**：
  1. **`NodeType::If` 端口结构化**：
     - 在 `src/api/definitions.rs` 中为 `NodeType::If` 增加显式 Flow 输出端口：`PortDefinition::new("out_next", PortType::Flow, "之后")`（与 `While`/`For` 的 `out_break`/继续流保持统一模式）；`out_true`、`elseif_*`、`out_false` 仅代表各自独立分支体，不再需要通过多分支重新连到同一后续节点猜汇合点。
     - 考虑向后兼容现有 `If` 图测试：当 `out_next` 未连线时，分支体照常生成到各自末端；当 `out_next` 已连线时，先依次生成 `if` / `elseif` / `else` 分支体，再继续生成 `out_next` 链。
  2. **移除 `find_join_node_many`**：
     - 删除 `src/code_gen/generator.rs` 中基于 `HashSet::into_iter().find(...)` 的非确定性汇合查找函数。
     - 重构 `generate_if`：依次生成 `out_true`、动态 `elseif_*`、折叠 `else`/`elseif` 链（每条分支生成到末端停下），最后调用 `self.follow_flow(label, node_id, "out_next", stop_at)?`。
  3. **确认 `Goto` 非终结流语义**：
     - 在 `generate_sequence` 的 `NodeType::Goto` 分支中保留 `self.follow_flow(label, node_id, "out_flow", stop_at)?`（`.code` 中 `Goto` 在下一帧生效，不会立即中止当前块中其后的清理/赋值语句）。
  4. **同步测试**：更新 `generator.rs` 中现有 `If` 测试用例，新增 `If` 多分支 + `out_next` 确定性生成测试。

### M1.4 逃生舱 1：`ParamValue::Expr(String)` 内联表达式

- **涉及文件**：`src/graph/node.rs`、`src/code_gen/generator.rs`、`src/ui/panels/properties.rs`、`src/ui/panels/param_text_edit.rs`、`assets/i18n/{zh,en,ja}.json`
- **具体改动**：
  1. **数据模型扩展（`src/graph/node.rs`）**：
     - 在 `ParamValue` 中新增变体（位于 `#[serde(untagged)]` 的 `Literal` 之前，保证 `{"expr": "..."}` 不会被反序列化吞进 `Literal(Value::Object)`）：
       ```rust
       /// 内联 .code 表达式（不加字符串引号，直接原样发射）
       Expr {
           #[serde(rename = "expr")]
           expr: String,
       },
       ```
     - 提供构造辅助 `ParamValue::from_expr(expr: &str) -> Self`。
  2. **代码生成器支持（`src/code_gen/generator.rs`）**：
     - `resolve_param_opt`、`resolve_condition`、`evaluate_data_output` 遇到 `ParamValue::Expr { expr }` 时，直接返回 `expr.trim().to_string()`（当 Data 端口有连线时仍优先使用 Data 端口连接值；未连线且为 `Expr` 时原样输出，不加引号、不走 `format_literal`）。
     - 验证 `If`/`While` 条件、`SetVariable` 右值、`Goto` 参数及普通函数/方法参数均可直接使用 `ParamValue::Expr`。
  3. **属性面板最小适配（`src/ui/panels/properties.rs`）**：
     - 在参数数据源模式（常量 / Data 引用 / 表达式）中增加「表达式（Expr）」选项；选中后通过 `ParamTextEdit::show()` 编辑单行 `.code` 表达式，并给出清晰视觉提示（如 `= expr` 前缀或占位提示 `"例如: timer + _timediff"`）。

### M1.5 逃生舱 2：`NodeType::RawCode` 原生代码片段节点

- **涉及文件**：`src/graph/types.rs`、`src/api/definitions.rs`、`src/code_gen/generator.rs`、`src/ui/panels/node_library/catalog.rs`、`src/ui/panels/properties.rs`、`assets/i18n/{zh,en,ja}.json`、`docs/node_types.md`
- **具体改动**：
  1. **节点定义**：
     - 在 `NodeType` 枚举新增 `RawCode`（同步更新 `src/graph/types.rs` 与 `src/api/definitions.rs` 变体计数断言测试）。
     - `NodeDefinition`（A 类）：输入 `in_flow`、输出 `out_flow`、参数 `code: ParamType::String`（默认 `""`），分类归入控制流/编辑器高级积木。
  2. **代码生成（`src/code_gen/generator.rs`）**：
     - 在 `generate_sequence` 增加 `NodeType::RawCode` 分支：将 `code` 按行拆分（保留块内相对缩进，忽略首尾空白行），逐行调用 `self.formatter.write_line(line)` 按当前容器缩进层级原样输出，随后调用 `self.follow_flow(label, node_id, "out_flow", stop_at)?`。
  3. **UI 与 i18n 守卫对齐**：
     - 在 `properties.rs` 为 `RawCode.code` 提供多行文本编辑区（注意按 `AGENTS.md` 与 `ui_design_spec.md` 令牌规范封装，处理 Tab/换行输入与非空校验）。
     - 在 `catalog.rs` 将 `RawCode` 注册到场景分类（如 `scene.mission_flow.control`）。
     - 在 `assets/i18n/{zh,en,ja}.json` 补齐 `node.RawCode.name`、`node.RawCode.description` 及相关参数/UI key，保证 `all_static_i18n_keys_exist_in_three_languages` 通过。
     - 同步更新 `docs/node_types.md` 的 A 类表格与节点清单。

### M1.6 `ListenerContainer` 代码生成止血与顶层/函数发射

- **涉及文件**：`src/code_gen/generator.rs`
- **具体改动**：
  1. **完整发射顺序（`CodeGenerator::run`）**：
     - 若 `self.graph.top_level` 存在且非空：从其 `entry_node_id()` 起按 0 缩进直接发射顶层语句（**不输出标签名 `name:`，不输出 `thread = _this`**）。
     - 遍历 `self.graph.threads`：
       - 若 `auto_start`，在顶层输出 `var_thread = CreateThread("first_label")`；
       - 输出该线程所有 `listeners` 的顶层/创建语句（支持 `CreateListener`、`CreateListenerLocal`、`CreateEventListener`、`CreateEventListenerLocal`）；
       - 生成线程所有 `labels` 的标签体（**仅首标签 / 线程入口标签传 `emit_thread_binding = true` 输出 `thread = _this`**）；
       - **补齐调用 `self.generate_label(&listener.inner, false)`** 生成每个监听器的标签体（修复当前仅输出 `CreateListener(...)` 而监听器体内节点完全丢失的 P0 悬空引用 Bug）。
     - 遍历 `self.graph.functions`：生成每个函数的标签体，传 `emit_thread_binding = false`（**禁止输出 `thread = _this`**，防止调用时向上透写覆盖外层 `thread` 变量）。

### M1.7 UI 最小联动（`SelectedContainer` 与工程树）

- **涉及文件**：`src/app.rs`、`src/ui/panels/project_tree.rs`、`src/ui/panels/overview.rs`
- **具体改动**：
  1. **重构 `SelectedContainer`**：
     - 从 `{ thread_idx: usize, kind: ContainerKind }` 改为扁平 4 态枚举：
       ```rust
       #[derive(Debug, Clone, Copy, PartialEq, Eq)]
       enum SelectedContainer {
           TopLevel,
           Function(usize),
           ThreadLabel { thread_idx: usize, label_idx: usize },
           ThreadListener { thread_idx: usize, listener_idx: usize },
       }
       ```
     - 更新 `App::current_label` / `label_ref` / `label_mut` 及删除容器时的选中回退逻辑（如删除后回退 `None` 渲染欢迎卡片）。
  2. **工程树（`project_tree.rs`）最小扩展**：
     - 增加「顶层初始化（Top-Level）」入口与「函数（Functions）」分组（支持 `Fn+` / `Del` / `Ren`）；
     - 线程下支持创建 `Listener` / `LocalListener` / `EventListener` / `EventListenerLocal`，并在选中 `EventListener*` 时支持编辑 `event_name`。
  3. **概览图（`overview.rs`）适配**：
     - 概览图同步展示 `functions` 与 `EventListener` 节点/连线，保持现有扁平布局，不引入嵌套复合图。

---

## 3. 建议实施顺序（4 个可独立验收的小 PR / Commit）

| 批次 | 包含任务 | 触及模块 | 独立验收点 |
|---|---|---|---|
| **PR-1** | M1.1 + M1.2 | `src/graph/`、`src/serializer/` | 新容器 JSON 往返、单 `Return` 入口、`is_valid_code_ident`、跨线程重名拦截、修复后 `check_no_cycles` 全绿 |
| **PR-2** | M1.3 + M1.6 | `src/api/definitions.rs`（仅 `If.out_next`）、`src/code_gen/generator.rs` | `If.out_next` 确定性生成、删除 `find_join_node_many`、`top_level`/`functions`/`ListenerContainer`/`EventListener` 标签体生成、`thread = _this` 仅线程入口生成 |
| **PR-3** | M1.4 + M1.5 | `src/graph/{node,types}.rs`、`src/api/definitions.rs`、`src/code_gen/`、`src/ui/panels/`、`assets/i18n/`、`docs/node_types.md` | `ParamValue::Expr` 序列化与无引号生成、`RawCode` 多行缩进生成、属性面板模式切换、i18n 守卫全绿 |
| **PR-4** | M1.7 | `src/app.rs`、`src/ui/panels/{project_tree,overview}.rs` | `SelectedContainer` 4 态切换、工程树新建/删除顶层块/函数/`EventListener`、颜色与 i18n 守卫全绿 |

---

## 4. 验收标准与测试清单

### 必须新增的单元测试与集成测试

1. `test_entry_node_id_accepts_return_and_skips_editor_only`：验证仅有单个 `Return`（无 `out_flow`）的标签能正确返回该节点作为入口，且 `Comment`/`Group`/`Meta` 不会被误选为入口。
2. `test_validator_rejects_invalid_identifiers_and_cross_thread_duplicate_labels`：验证 `"Listener 1"`、含空格或保留字的标签名及跨线程重复 `"main"` 被正确拦截。
3. `test_validator_requires_event_name_for_event_listener`：验证 `EventListener`/`EventListenerLocal` 缺失 `event_name` 时返回验证错误。
4. `test_if_out_next_deterministic_generation`：验证 `If` 多分支各自完成后确定性执行 `out_next`，不再依赖 `HashSet` 顺序。
5. `test_listener_and_event_listener_generate_label_bodies`：验证 `ListenerContainer` 不再悬空，同时输出创建调用与完整回调标签体，且不插入 `thread = _this`。
6. `test_top_level_and_functions_generation`：验证 `top_level` 无标签头生成在最前，`functions` 标签体不生成 `CreateThread` 也不生成 `thread = _this`。
7. `test_param_value_expr_roundtrip_and_codegen`：验证 `{"expr": "timer + _timediff"}` JSON 往返无损，且代码生成原样输出（不加引号）。
8. `test_raw_code_preserves_multiline_indentation`：验证 `RawCode` 节点在 `If`/`While` 内外均能按当前缩进逐行发射。

### 合并门槛

- `cargo test` 全部通过（现有 198 lib + 9 integration + M1 新增测试 0 失败）；
- `cargo clippy --lib` 0 warnings（严禁 `unwrap`/`expect`/`unsafe`）；
- `no_bare_color32_outside_theme` 与 `all_static_i18n_keys_exist_in_three_languages` 守卫测试通过。
