# M3 阶段规划（v3 推倒重来）：高层任务宏积木 + AST 降级编译

> **阶段定位**：M3 / 三阶段推倒重来第三阶段（**暂未实施**，仅保留高层工作包框架）  
> **前置条件**：[M1 v3 内核与 AST 编译器](TODO_M1_graph_kernel.md) 与 [M2 v3 编辑器 UI 重建](TODO_M2_api_and_compiler.md) 全部完成合并  
> **目标状态**：基于 M1 预留的 `NodeKind::Macro` 与 `CodeAst`，把高频 `.code` 状态机样板封装为开箱即用的任务宏积木，在编译期直接降级（Lower）为 100% 合法的原生 `CodeAst`，实现比手写 `.code` 快 5–10 倍的创作效率。

---

## 1. 阶段目标

1. 吸收官方 `docs/examples/Test/common.code` 封装 `wait_listener` / `generic_listener` 的实战经验，让非程序员作者无需手搭 `_timediff` 帧累加和状态机样板代码。
2. 所有宏积木在编译器层统一降级为原生 `CodeAst`，保持输出脚本纯净无外部隐藏依赖。
3. 强化逃生舱（`ParamValue::Expr` / `RawCode`）与领域选择器的协同编辑体验。

---

## 2. 核心工作包（高层清单）

### M3.1 `Macro → CodeAst` 降级管线
- 在 M1 的 `lower_module_to_ast` 中扩展 `NodeKind::Macro` 展开器。
- 自动为宏生成的匿名子阶段、匿名 `Listener` 与内部计时/状态变量分配唯一作用域安全标识符，彻底规避 `.code` 作用域向上透写冲突。

### M3.2 高频任务宏积木库
- **「等待 X 秒」宏**：编译降级为标准 `Listener + _timediff + Goto` 状态跳转；
- **「等待事件触发」宏**：编译降级为 `CreateEventListener` / `Listener + GetEvent`；
- **「区域 / 条件持续达标（含进度条面板）」宏**：对标 `Test/common.code` 的 `generic_listener`，配置区域、条件、持续秒数与面板提示后自动生成完整监听、进度条更新与回退重置逻辑；
- **「发送聊天消息并等待按钮分支」宏**：支持动态增减按钮分支端口，编译降级为 `CreateMessengerChat + Add + SetButtons + Listener + Clicked`；
- **「场景切换 / 状态触发器」宏**：封装 `_stagechanged` 与高频状态监测样板。

### M3.3 表达式与代码片段智能辅助
- 基于 M2 引入的 **CodeMirror 6** 编辑器扩展，为 `ParamValue::Expr` 与 `RawCode` 提供 `_state.*` 路径、当前 `MissionFlow` 共享变量与 `ApiCatalog` 函数名的自动补全与轻量语法提示。

---

## 3. 验收门槛

- **新手基准任务端到端验证**（*在 Park 场景且暴露状态下持续 5 秒 → 显示进度条面板 → 完成后加 100 RP → 发聊天消息等点击确认*）：
  - 在 v3 编辑器内所需宏积木 ≤ 5 个；
  - 编译输出的 `.code` 100% 符合官方原生语法，可直接被游戏加载器执行；
- `cargo test` 全套件通过，`cargo clippy --lib` 0 warnings。
