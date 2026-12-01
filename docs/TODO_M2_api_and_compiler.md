# M2 阶段规划（v3 推倒重来）：标杆调研 + Tauri v2 / React Flow 前端重建

> **阶段定位**：M2 / 三阶段推倒重来第二阶段（**暂未实施**，仅保留高层门禁与框架）  
> **前置条件**：[M1 图内核、积木/宏中层底座与高质量黄金标准](TODO_M1_graph_kernel.md)（含 M1.6b 与 M1.7）全部验收通过  
> **前端技术选型**：**Tauri v2（Rust 后端）+ React / TypeScript + Vite + pnpm + Tailwind CSS + React Flow（`@xyflow/react`）+ CodeMirror 6**（Windows 端复用系统 WebView2）

---

## 1. M2.0 前置门禁：脚本生成类 VPL 标杆调研与 4 项产品拍板（开工前必做）

在正式细化 M2 前端工程计划并写第一行前端代码之前，必须先完成针对“**面向 `.code` 脚本生成的编程积木/节点混合工具**”的行业标杆调研（**不以不生成代码的 ComfyUI 为唯一参照**），并由项目负责人拍板以下 **4 个未定论核心产品问题**：

### 调研标杆参考清单
1. **Microsoft MakeCode**（积木块 ↔ Python/TypeScript 脚本生成与代码视图切换机制）
2. **Google Blockly / Scratch**（嵌入式表达式槽、C 形控制流积木、Mutator 动态分支形变）
3. **Unreal Engine Blueprints**（原生可连线节点、Collapsed Graph / Macro、Math Expression 节点与原生节点混连）
4. **GDevelop / RPG Maker**（非程序员事件条件表 + 动作积木 + 原生脚本块逃生舱）
5. **Yarn Spinner / Node-RED**（宏观状态/流程连线 + 局部代码节点）

### 必须拍板的 4 个未决问题
1. **积木颗粒度（多还是少）**：前端节点库直接暴露多少个底层原语/官方 API 积木，vs 收拢为多少个高频场景化积木？
2. **积木本身的连接形态（可连线原生节点 vs 封闭参数表单预制菜）**：预制游戏模板积木是像原生节点一样开放端口与任意积木连线，还是主要通过内部填参 / 嵌入 `ParamValue::Var`/`Op` 表达式槽来工作？
3. **画布上积木生成代码的自定义机制与后果**：当开发者对某个已放置积木生成出的 `.code` 不满意时，如何自定义？自定义后如何与积木同步？需对比裁决三条路线：
   - **路线 A（单向打散 / Eject）**：支持一键把高层积木“拆解为底层原语积木”或“弹出为 `RawCode` 代码块”自由改写（不可逆回原高层积木，工程成本稳健、零黑盒）；
   - **路线 B（局部覆写槽）**：保留积木外壳，仅允许对特定生成片段或参数切入自定义表达式/覆写；
   - **路线 C（局部双向同步）**：允许直接修改单块生成代码并反解析回积木参数（需引入局部 `.code` 解析器，评估成本与可行性）。
4. **微观阶段内部编辑形态**：宏观层用 React Flow 画 `MissionFlow → PhaseBlock` 阶段流已无悬念；单个 `PhaseBlock` / `FunctionBlock` / `ListenerBlock` 内部，是采用 **「Blockly/MakeCode 式垂直磁吸积木流 + 嵌入式表达式槽」**，还是 **「React Flow 节点连线画布 + 嵌入式表达式槽」**？

> **边界约束**：在 M2.0 调研结论与上述 4 项拍板落地前，**暂不细化 M2.1–M2.4 的具体 UI 工程细节**。

---

## 2. 高层施工框架（待 M2.0 拍板后细化）

### M2.1 Tauri v2 壳与 Rust IPC 桥接层
- 初始化 Tauri v2 应用骨架与 `frontend/`（React + TypeScript + Vite + pnpm + Tailwind CSS）。
- 将 M1 的 `ProjectV3`、`MissionModule`、`ApiCatalog`、`GraphValidator` 诊断、`compile_module_with_symbols` 及 `assets/` 领域数据封装为类型安全的 `#[tauri::command]` IPC 接口（后端错误使用可序列化的 `FlowError`）。

### M2.2 宏观阶段流图 + 微观块内编辑器
- 左侧工程树管理 `Init`、`MissionFlow` / `Phases`、`Functions`、`Listeners` 与多 `.code` 文件切换（兼容外部手写 `.code` 保护机制）。
- 主工作区基于 `@xyflow/react` 呈现宏观任务阶段流；微观块内编辑器按 M2.0 最终拍板形态落地，配套前端撤销/重做命令栈。

### M2.3 数据驱动积木库、三态属性面板与领域选择器
- 积木库分类、搜索、收藏与参数槽位完全由 M1 `ApiCatalog` 驱动。
- 参数槽位支持 **常量 / 变量点选 (`Var`) & 结构化运算槽 (`Op`) / 上游输出 (`Ref`) / 原生表达式 (`Expr`)**；常量模式挂载由 `assets/` 驱动重建的现代化领域弹窗（服装/玩具命名空间、场景坐标、`_state` 探针、`CreateCondition` 条件构造器）。

### M2.4 CodeMirror 6 集成与实时诊断面板
- 底部面板集成 **CodeMirror 6**，提供带 `.code` 语法高亮的实时预览、v3.0 JSON 预览与点击定位跳转的校验错误列表；同时服务于 `RawCode` 代码片段与专家表达式编辑。

---

## 3. 验收门槛（框架级）

- 完成 M2.0 调研报告与 4 项设计拍板后再启动细化实施；
- 最终可通过 Tauri v2 桌面端完整创建、编辑、保存（JSON v3.0）、加载并导出可被 CM2 加载器执行的 `.code` 工程，且兼容外部手写 `.code` 混编工程。
