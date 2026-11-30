# M2 阶段规划（v3 推倒重来）：v3 编辑器 UI 重建与任务工作流

> **阶段定位**：M2 / 三阶段推倒重来第二阶段（**暂未实施**，仅保留高层工作包框架）  
> **前置条件**：[M1 图内核 + 声明式 API + `.code` AST 编译器](TODO_M1_graph_kernel.md) 全部完成验收  
> **目标状态**：围绕 v3 `MissionModule` 与 `ApiCatalog` 重建桌面编辑器 UI，最大化复用既有视觉令牌与领域选择器资产，将用户交互从“底层 AST 连线”升级为“任务制作器”。

---

## 1. 阶段目标

1. 在不耦合旧 v2 容器索引的前提下，重建适配 v3 `MissionModule`（`Init` / `MissionFlow` / `Phase` / `Function` / `Listener`）的 `src/app.rs` 状态与画布工作流。
2. 全面复用已通过审计的高价值 UI 资产：`src/ui/theme.rs`（Design Tokens）、`src/ui/token_widgets.rs`、`ParamTextEdit`、命名空间/坐标/`_state`/条件组合选择器与三语 i18n 基础设施。
3. 以 `ApiCatalog` 数据驱动节点库与属性面板，彻底淘汰 188 个节点的手写表单特判。

---

## 2. 核心工作包（高层清单）

### M2.1 应用状态、工程树与 Undo/Redo 重建
- 重构 `App` 容器选中态与撤销/重做命令栈，支持在 `Init`、各 `MissionFlow` 及其 `Phase`、`Functions`、`Listeners` 之间无缝切换。
- 重建 `project_tree.rs`：清晰呈现工程内的任务流（`MissionFlow`）、阶段（`Phase`）、函数库与监听器，支持新建/重命名/删除与跨文件标签跳转提示。

### M2.2 顶层任务阶段流视图（Phase Graph）+ 阶段内部流图画布
- 为 `MissionFlow` 提供宏观阶段状态机视图：展示各 `PhaseBlock` 与 `Goto` 流转关系，以及任务级共享变量/面板对象声明区。
- 双击阶段进入内部流图编辑；画布适配精简后的 `NodeKind`（含 `If.out_next`、动态分支、内联表达式标记与 `RawCode` 代码块节点）。

### M2.3 数据驱动节点库与三态参数属性面板
- 节点库分类与搜索直接读取 `ApiCatalog`（支持按场景分类、对象方法、最近使用与收藏）。
- 属性面板参数编辑器统一支持 **「常量 / Data 连线 / 内联表达式 `Expr`」** 三态切换：
  - 常量模式自动挂载既有的 `namespace_picker`、`coordinate_picker`、`state_picker`、`condition_editor` 与枚举下拉；
  - `Expr` 模式通过 `ParamTextEdit` 输入单行 `.code` 表达式；
  - `RawCode` 节点提供多行代码编辑框。

### M2.4 实时 `.code` 预览、v3.0 JSON 预览与验证反馈面板
- 底部面板直接接入 M1 的 `lower_module_to_ast` + `CodeEmitter` 与 `GraphValidator::collect_errors`，实时预览干净合法的 `.code` 输出及跨文件错误诊断。

---

## 3. 验收门槛

- 可全程通过 GUI 完成一个多阶段任务的创建、编辑、保存（JSON v3.0）、加载与 `.code` 导出；
- `no_bare_color32_outside_theme` 颜色守卫、`all_static_i18n_keys_exist_in_three_languages` 三语守卫、`cargo test` 与 `cargo clippy --lib` 全部通过。
