# M3 阶段规划：高层任务宏积木 + 编译降级（Lowering）

> **阶段定位**：M3 / 三阶段重构第三阶段（**暂未实施**，仅保留高层工作包框架）  
> **前置条件**：[M1 图内核止血 + 逃生舱](TODO_M1_graph_kernel.md) 与 [M2 声明式 API 契约 + 编译器 P0 修复](TODO_M2_api_and_compiler.md) 全部完成合并  
> **目标状态**：把 CM2Editer 从“正确翻译 `.code` 的图形工具”升级为“**对非程序员 Mod 作者比手写 `.code` 快 5–10 倍的 CustomMissions2 任务制作器**”。

---

## 1. 阶段目标

1. 吸收官方示例 `docs/examples/Test/common.code` 的成熟模式，把 `.code` 中最繁琐、最易出错的非阻塞状态机样板封装为**开箱即用的高层任务宏积木**。
2. 通过**编译降级（Macro Lowering Pass）**，在代码生成阶段自动将宏积木展开为 100% 合法的原生 `.code`（自动生成不冲突的匿名标签、匿名 `Listener`、`_timediff` 计时与清理语句），绝不输出游戏引擎不存在的假函数。
3. 强化可视化编辑器的核心护城河：**领域数据选择器**（服装/条件/坐标/`_state`）与 **宏观阶段状态机视图**。

---

## 2. 核心工作包（高层清单）

### M3.1 宏降级管线（Macro Lowering Pass）
- 在 `ContainerGraph` → `CodeGenerator` 之间设计一层独立、可单测的宏降级 pass（或显式展开上下文）。
- 统一管理编译期生成的唯一标签名、唯一监听器变量名与局部变量提升（确保不与用户手写标签/变量重名，也不触发 `.code` 作用域向上透写污染）。

### M3.2 修复并升级现有 4 个非官方“假原生”节点
- **`Wait(seconds)`**：不再输出不存在的 `Wait(...)`；自动降级编译为标准 `Listener + _timediff` 累加 + `Goto` 续接标签（或复用内置安全模板）。
- **`WaitForEvent(event)`**：不再输出不存在的 `WaitForEvent(...)`；降级编译为 `CreateEventListener` / `CreateEventListenerLocal` 回调或 `Listener` 轮询 `GetEvent`。
- **`ForeachNode`**：不再输出社区模组自写函数 `Foreach(...)`；统一合并或降级为原生 `for item in list` 循环。
- **`WaitForThread` & `DestroyListener`**：评估 `WaitForThread` 的下线或基于完成标志变量的等待展开方案；`DestroyListener` 改为显式接收目标对象端口并输出 `{obj} = null`。

### M3.3 新增高频任务宏积木（直接对标真实模组痛点）
- **「区域 / 条件持续达标（含进度条面板）」宏**（对标 `Test/common.code` 的 `generic_listener`）：配置场景/区域、条件表达式、持续秒数与面板提示文本，自动生成 `CreateArea` + `CreateMissionPanel` + `CreateListenerLocal` + `_timediff` 进度条更新 + 超时/离开重置 + 达标跳转。
- **「发送聊天消息并等待按钮选择」宏**：支持动态添加多个按钮分支端口，每个按钮长出独立 `Flow` 输出，自动降级为 `CreateMessengerChat` + `Add` + `SetButtons` + `Listener` 检测 `Clicked()` + 清理。
- **「场景切换 / 状态触发器」宏**：封装 `_stagechanged` 与常见状态检测样板，免去新手手写帧轮询与 4 种 Listener 选型困惑。

### M3.4 领域可视化与阶段编排体验增强
- 为 `ParamValue::Expr` 与 `RawCode` 增加轻量 `_state.*` / 局部变量名 / 内置函数自动补全与常见语法检查。
- 强化服装 ID、动作/技能/物品、条件组合 `[A, (B, C), !D]`、三维坐标预设与 `_state` 探针的一站式点选联动。
- 探索顶层**任务阶段流视图（Phase / Stage Graph）**，让用户在一个视图内俯瞰阶段跳转，双击阶段再编辑内部动作流，进一步降低多容器切换的碎片化体验。

---

## 3. 验收门槛

- **新手基准任务端到端验证**（*在 Park 场景且暴露状态下持续 5 秒 → 显示进度条面板 → 完成后加 100 RP → 发聊天消息等点击确认*）：
  - 在编辑器内所需高层积木 ≤ 5 个（操作路径显著快于手写 `.code`）；
  - 导出的 `.code` 100% 符合官方文档原生语法，零捏造函数调用；
- `cargo test` 全套件通过，`cargo clippy --lib` 0 warnings。
