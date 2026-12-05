# CM2Editer 项目 TODO

> **架构阶段**: **v3 推倒重来架构**（不适配 v2.0 与旧 egui 原型）
> **更新日期**: 2026-12-05
> **核心目标**: 先构建兼顾「Python 积木式表达 + 可扩充游戏模板接口」的 Rust v3 纯后端内核与高水准 `.code` 黄金标准（M1），再通过标杆调研拍板积木形态并重建 Tauri v2 + React Flow 桌面端（M2），最后沉淀预包装游戏逻辑模板库（M3）。
> **已归档旧文档**: 12 份 v1/v2/egui 设计与节点文档（`ui_design_spec`、`node_types`、`architecture_evaluation` 等）已于 `2026-12-01` 归档至 `docs/archive/`。

---

## 当前基线（实测）

- **最新代码提交**: M1.7b 红队审计收口完成（关闭 4 P1 + 4 P2 优化，M1 全量封板就绪）
- **自动化测试**: `cargo test --offline` **302 passed / 0 failed**（`src/lib.rs` 286 + 集成测试 16：`code_gen` 4 + `examples_verify` 1 + `json_roundtrip` 4 + `v3_golden_snapshots` 7；另 1 项既有 doctest ignored）
- **静态检查**: `cargo clippy --offline --lib`（v3 活跃模块 0 warnings，仅旧封存 UI/v2 存在 14 条 `float_literal_f32_fallback` 与 `src/api/namespace.rs` 1 条 `redundant_clone` 既有提示）与 `cargo clippy --offline --test v3_golden_snapshots`（0 warnings）
- **红队审计现状**: [docs/audit/2026-12-05_m1_7_redteam_audit.md](audit/2026-12-05_m1_7_redteam_audit.md) 全部 **4 P1 + 4 P2（P2-1~P2-4）** 已关闭（仅结构拆分 P2-5 延后至 M2 前评估），待快速复核后正式解锁 M2.0/M2

---

## 三阶段路线图总览

### M1 — v3 纯后端内核、积木/宏中层基础与高质量黄金标准（[详细工程计划](TODO_M1_graph_kernel.md)）

- [x] **M1.1–M1.5（已完成并过两轮红队审计）**：`backup/v2-final-before-v3` 封存、`.code` AST 与权威发射器、单一声明式 `ApiCatalog`、v3 `MissionModule` 与 `GraphValidator`、`lower_module_to_ast` 编译器核心。
- [x] **M1.6（首轮落地）**：JSON v3.0 序列化（`src/serializer/v3.rs`）、`ProjectV3` 工程管理（`src/project_v3.rs`）、4 组成对黄金夹具与 P2-1/P2-2/P2-3 收口。
- [x] **M1.6b（已完成）**：关闭 M1.6 红队审计的全部 **1 P0 + 5 P1**（防覆写外部 `.code` 原文、原子更新校验、`MissionMetaV3`、防自嵌套导出与大小写判重、`UNKNOWN_PARAM` 校验、修复快照运行期语义错误与非零坐标），并复现确认。
- [x] **M1.7（开发与自测已完成 ✅，待终审放行）**：
  1. [x] 补齐 `init_body` `bind_local` 与 `PhaseBlock.local_functions`（告别构造手写 `Expr` 与局部回调污染全局）；
  2. [x] 补齐 `ParamValue::Var` + 轻量结构化表达式槽 + 块级作用域变量表 + `ParamValue::Expr` 词法预检；
  3. [x] 升级 `LoweringContext` 宏降级基础接口（唯一符号分配 + 伴生监听器/子标签注入 + 续接切分 Continuation Splitting），并用 1 个最小探针宏 `wait_seconds` 验证扩充性；
  4. [x] 同步关闭 M1.6b 复审 `P1-A`/`P2-2`/`P2-3`/`P2-4`，重建 4 组零 `Expr` 高质量黄金快照（含探针宏快照）、更新 `docs/json_schema.md` 为 v3.0、收口 `FlowError: Serialize`，待终审放行。

### M2 — 行业标杆调研 + Tauri v2 / React Flow 前端重建（[阶段框架 TODO](TODO_M2_api_and_compiler.md)）

> 当前保持高层框架，待 M1.7 完工并完成 M2.0 调研拍板后再细化工程计划。

- [ ] **M2.0 前置门禁（标杆调研与 4 项积木产品拍板）**：对标 MakeCode / Blockly / UE Blueprints / GDevelop / Node-RED，明确：① 积木颗粒度多与少；② 原生可连线节点 vs 封闭预制模板形态；③ 用户自定义已放置积木生成代码的机制与后果（打散/Eject/覆写/双向）；④ 阶段内部编辑形态（磁吸积木流 vs 连线+表达式槽）。
- [ ] **M2.1–M2.4（前端施工框架）**：Tauri v2 `#[tauri::command]` IPC 桥接、`@xyflow/react` 阶段流与内部画布、由 `ApiCatalog` 驱动的三态属性面板与领域选择器（复用 `assets/`）、CodeMirror 6 `.code` 高亮预览与代码逃生舱编辑。

### M3 — 预包装游戏逻辑模板库与智能编辑增强（[阶段框架 TODO](TODO_M3_macro_lowering.md)）

> 待 M2 完成后细化。

- [ ] **M3.1–M3.3**：基于 M1.7 `LoweringContext` 批量封装高频游戏逻辑预制模板（等待、区域/条件持续达标进度条、聊天按钮分支、场景/状态触发器等），并在 CodeMirror 6 中提供 `_state.*` / 作用域变量 / `ApiCatalog` 智能补全。

---

## Agent 交付规则

1. **更新 `CHANGELOG.md`** — 每次功能/文档交付后在 `## [Unreleased]` 顶部追加条目。
2. **更新 `docs/TODO.md` 与对应阶段 TODO** — 标记已完成任务 ✅，追加工作日志条目。
3. **`cargo test` 与 `cargo clippy --lib` 全过再 commit** — `cargo clippy --lib` 保持 0 warnings，严禁 `unwrap`/`expect`/`unsafe`。
4. **任何任务完成后必须提交一次 commit** — 不要留下计划内未提交改动（`docs/audit/` 本地审计记录保持未跟踪原样，不随意夹带提交）。
5. **commit message 用中文前缀** — 格式 `<类型>: <简要描述>`（新增/修复/文档/重构/测试/杂项）。
6. **存在任何未提交源码更改时，禁止恢复记录** — 若 `git status --short` 显示未提交源码改动，不得执行 `git checkout -- <file>`、`git reset --hard`、`git restore` 等覆盖操作；必须先让用户确认或 commit。
7. **重大文档变更需归档** — 将旧版放入 `docs/archive/`。

---

## Agent 工作日志

| 日期 | 任务编号 | 说明 | 状态 |
|------|----------|------|------|
| 2026-12-06 | M1.7b | 关闭 [`docs/audit/2026-12-05_m1_7_redteam_audit.md`](audit/2026-12-05_m1_7_redteam_audit.md) 全部 **4 P1 + 4 P2（P2-1~P2-4）**：`validation.rs`/`lower.rs` 修复 `P1-1`（禁止含 `local_listeners`/`local_functions` 的阶段使用异步续接宏，并将 `phase.local_listeners` `auto_spawn` 前置至 `phase.body` 之前）与 `P1-3`（宏参数校验错误 `edge_id` 统一为 `None`）；`docs/json_schema.md` 修复 `P1-2`（对齐 `LocalizedText::ByLang`、`SettingV3` 6 变体、`ApiDefaultValue` 7 变体、`Edge.waypoints`、`Node.label`）；`project_v3.rs` 修复 `P1-4`（`update_module_graph` 改用 `lower_module_to_ast_with_symbols`）与 `P2-4`（`open()` 逐模块独立对比保留 `code_text_dirty`）；顺带完成 `P2-1`（`expr_lexer.rs` 括号栈 + `. Destroy()` 空格绕过拦截）、`P2-2`（`lower.rs` 精确过滤 14 个官方 `_` 保留名，允许用户 `_` 变量跨等待透传）与 `P2-3`（`macro_expand.rs` 缓存非常量 `wait_seconds` 时长表达式）；`cargo test --offline` **302 passed / 0 failed**（286 lib + 16 integration），v3 Clippy 0 warnings | 已完成 |
| 2026-12-05 | M1.7 | 完成 **M1.7.1–M1.7.4** 与 M1.6b 复审剩余项（`P1-A`/`P2-2`/`P2-3`/`P2-4`）：新增 `Node.bind_local`、`PhaseBlock.local_functions`、`ParamValue::Var`/`Op(ParamExpr)`、`ScopeVars` 块级作用域表（未声明仅 `UNDECLARED_VAR` Warning）、`expr_lexer::validate_inline_expr_syntax`；新建 `src/code_gen/macro_expand.rs`（`LoweringContext`/`MacroExpander`/`WaitSecondsExpander`）并改造 `BlockLowerer` 支持续接切分（`continuation_tails`、克隆 `visited_flow`、顺序多等待不重复尾链 `terminated_by_async_macro`、分支内防穿透 `return`、跨 `Goto` 按需局部透传及禁用上下文拦截）；重建 `snapshot1_test_mission` / `snapshot2_messenger` / `snapshot3_hud_state`（含 `_state.NPCs.Count() > 0` 保护）并新增 `snapshot4_wait_macro`（4 组黄金夹具 `ParamValue::Expr` 均为 0）；定稿 `docs/json_schema.md` v3.0 与 `FlowError` IPC 序列化；`cargo test --offline`（281 lib + 16 integration = 297 passed, 0 failed），v3 活跃代码与集成测试 Clippy 0 warnings | 已完成 |
| 2026-12-05 | M1.6b | 关闭 [`docs/audit/2026-12-01_m1_6_redteam_audit.md`](audit/2026-12-01_m1_6_redteam_audit.md) 全部 **1 P0 + 5 P1** 基础阻塞：`src/project_v3.rs` 修复 `P0-1`（外部/脏 `.code` 不写空 `.code.json`、`open` 保留磁盘外部改写并置 `code_text_dirty`）、`P1-1`（`update_module_graph` 工程符号表全校验与编译事务化提交）、`P1-2`（新增官方双形态 `MissionMetaV3`/`LocalizedText`/`SettingV3` 并通过 `Test`/`MessengerExample` 实测）与 `P1-3`（自嵌套导出拦截与大小写不敏感模块归并/判重）；`src/graph/v3/{validation,mod}.rs` 与 `src/code_gen/lower.rs` 修复 `P1-4`（`UNKNOWN_PARAM` 校验、共享 `select_best_method_overload` 防 0 参静默清空反转）；重建 `tests/fixtures/v3_golden/` 3 组黄金快照并更新 `tests/v3_golden_snapshots.rs` 修复 `P1-5`（`waitforconfirm` 监听、`chatoutput/delay` 监听、`watch_tick` 每帧监测、`lastzone=zone` 透传与全量非零画布坐标）；`cargo test --offline`（269 lib + 14 integration = 283 passed）全部通过，v3 活跃代码 Clippy 0 warnings | 已完成 |
| 2026-12-01 | 文档 | 按 v3 新目标重整文档体系：归档 12 份已废弃的 v1/v2/egui 文档至 `docs/archive/*_20261201_v2archive.md`；升级 `AGENTS.md`（v4.0-v3-architecture）与 `README.md`；重排 `docs/TODO.md`，细化 `docs/TODO_M1_graph_kernel.md`（新增 M1.6b 基础阻塞与 M1.7 中层积木表达/宏接口底座/重建黄金标准工程计划），并在 `docs/TODO_M2_api_and_compiler.md` 新增 M2.0 标杆调研与 4 项积木设计未决问题门禁；经红队复核无误后提交 | 已完成 |
| 2026-12-01 | M1.6 | 实施 v3 架构 **M1 Step 5（M1.6）**：新增 `src/serializer/v3.rs`、`src/project_v3.rs`、4 组成对黄金夹具与 `tests/v3_golden_snapshots.rs`（5 组端到端集成测试），合并清零 P2-1/P2-2/P2-3；`cargo test`（264 lib + 14 integration）通过，`cargo clippy --lib` 0 warnings（后续红队审计 `0230f58` 发现 1 P0 + 5 P1 转入 M1.6b 处理） | 已完成 |
| 2026-12-01 | 修复 | 关闭 M1.4 + M1.5 第二轮红队复审剩余 2 项 P1 缺陷（`lower.rs` P1-A、`validation.rs` P1-B）；`cargo test`（258 lib + 9 integration）全过、`cargo clippy --lib` 0 warnings | 已完成 |
| 2026-12-01 | 修复 | 完成 M1.4 + M1.5 首轮红队审计全部 5 项 P0、5 项 P1 及 P2-1/P2-2/P2-3 缺陷修复；`cargo test`（256 lib + 9 integration）全过、`cargo clippy --lib` 0 warnings | 已完成 |
| 2026-12-01 | M1.5 | 实施 v3 架构 **M1 Step 4**：新增 `src/code_gen/lower.rs`（`lower_module_to_ast` / `compile_module` / `compile_module_with_symbols`），`cargo test`（245 lib + 9 integration）通过 | 已完成 |
| 2026-12-01 | M1.4 | 实施 v3 架构 **M1 Step 3**：新增 `src/graph/v3/{mod,value,edge,node,module,validation}.rs`，`cargo test`（237 lib + 9 integration）通过 | 已完成 |
| 2026-12-01 | M1.3 | 实施并审计修复 `src/api/catalog/` 单一声明式官方 API 目录（`cargo test` 228 lib + 9 integration 通过） | 已完成 |
| 2026-12-01 | M1.1–M1.2 | 创建 `backup/v2-final-before-v3`；实现 `src/code_gen/ast.rs` 与 `emitter.rs` 并完成红队修复（`cargo test` 217 lib + 9 integration 通过） | 已完成 |
| 2026-11-30 | 文档 | 修正 M1–M3 分阶段 TODO 为 v3 推倒重来架构并确定 M2 采用 Tauri v2 + React Flow 选型；完成 `.code` DSL 全量文档纠偏（`e1f0dd0`、`ac55613`） | 已完成 |
