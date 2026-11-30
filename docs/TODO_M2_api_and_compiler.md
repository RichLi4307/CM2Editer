# M2 阶段规划（v3 推倒重来）：Tauri v2 + React Flow 前端重建与任务工作流

> **阶段定位**：M2 / 三阶段推倒重来第二阶段（**暂未实施**，仅保留高层工作包框架）  
> **前置条件**：[M1 图内核 + 声明式 API + `.code` AST 编译器](TODO_M1_graph_kernel.md) 全部完成验收  
> **前端技术选型**：**Tauri v2（Rust 后端）+ React / TypeScript + Vite + pnpm + Tailwind CSS + React Flow（`@xyflow/react`）+ CodeMirror 6**（Windows 端复用系统 WebView2）  
> **目标状态**：围绕 v3 `MissionModule` 与 `ApiCatalog` 构建现代桌面任务制作器，彻底摆脱即时模式 UI（egui）在复杂画布、多行代码编辑、表单焦点与窗口停靠上的局限。

---

## 1. 阶段目标与技术栈职责划分

1. **Rust 后端职责（100% 复用 M1 内核）**：负责 `MissionModule` 状态管理、工程文件读写（JSON v3.0 / `meta.json` / `.code` 导出）、`ApiCatalog` 查询、`GraphValidator::collect_errors` 校验与 `.code` AST 编译，通过 Tauri v2 `#[tauri::command]` IPC 暴露类型安全接口。
2. **React + TypeScript 前端职责（`frontend/`）**：
   - 使用 **`@xyflow/react`** 承担顶层阶段流图与阶段内部节点画布（缩放/平移、MiniMap、框选、网格吸附、自定义端口与连线）；
   - 使用 **CodeMirror 6** 承担 `.code` 语法高亮实时预览以及 `RawCode` / `ParamValue::Expr` 编辑体验；
   - 复用既有 `assets/` 领域数据（7 个命名空间 JSON、坐标预设、`_state` 树、`CreateCondition` 条件语法与三语 i18n），用 React + Tailwind CSS 重建现代化的悬浮选择器弹窗，告别 `src/ui/` 旧 egui 代码。

---

## 2. 核心工作包（高层清单）

### M2.1 Tauri v2 壳与 Rust IPC 桥接层
- 初始化 Tauri v2 应用骨架与 `frontend/`（React + TypeScript + Vite + pnpm + Tailwind CSS）。
- 定义清晰的 Tauri IPC Command 与前端 TypeScript 类型契约：工程新建/打开/保存/导出、`MissionModule` 读写、`ApiCatalog` 元数据加载、`assets/` 命名空间/坐标/翻译加载、`GraphValidator` 诊断与实时 `.code` 生成。

### M2.2 React Flow 顶层阶段流视图（Phase Graph）+ 阶段内部节点画布
- 左侧工程树管理 `Init`、各 `MissionFlow` 及其 `Phases`、`Functions`、`Listeners` 与工程文件切换。
- 主工作区基于 `@xyflow/react` 实现：
  - **顶层阶段流视图**：直观展示 `MissionFlow` 内各 `PhaseBlock` 的 `Goto` 流转与任务级共享变量/对象；
  - **内部流图画布**：编辑单阶段/函数/监听器的结构化节点流（含 `If.out_next`、动态分支、`SpawnThread`/`SpawnListener`、`RawCode` 等），配套前端撤销/重做命令栈。

### M2.3 数据驱动节点库、三态属性面板与领域选择器
- 节点库分类、模糊搜索、最近使用与收藏列表直接由 M1 `ApiCatalog` 动态生成，不再硬编码 188 个节点面板。
- 属性面板参数编辑器统一支持 **「常量 / Data 连线 / 内联表达式 `Expr`」** 三态切换：
  - 常量模式自动挂接重建后的现代化领域弹窗（服装/玩具/外观命名空间选择器、场景坐标选择器、`_state` 路径探针、`CreateCondition` 组合表达式构造器与枚举下拉）；
  - `Expr` 模式内嵌单行表达式编辑；`RawCode` 节点内嵌 CodeMirror 6 多行代码区。

### M2.4 CodeMirror 6 集成与底部诊断/预览面板
- 底部可折叠多标签/分栏面板集成 **CodeMirror 6**：
  - `.code` 实时预览（自定义 `.code` 词法高亮、行号、只读与快捷复制）；
  - v3.0 JSON 预览；
  - `GraphValidator` 批量错误与跨文件引用诊断列表（点击跳转定位到对应容器/节点）。

---

## 3. 验收门槛

- 可全程通过 Tauri v2 桌面端完成多阶段任务的创建、编辑、保存（JSON v3.0）、加载与 `.code` 导出；
- Rust 后端 `cargo test` & `cargo clippy --lib` 0 warnings；
- 前端 TypeScript 类型检查（`tsc --noEmit`）与 Vite 生产构建通过，Tauri 桌面打包可正常启动与调用后端命令。
