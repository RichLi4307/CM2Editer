# M2 阶段规划：声明式 API 契约 + 编译器 P0 修复

> **阶段定位**：M2 / 三阶段重构第二阶段（**暂未实施**，仅保留高层工作包框架）  
> **前置条件**：[M1 图内核止血 + 逃生舱](TODO_M1_graph_kernel.md) 全部完成合并  
> **目标状态**：消除 `definitions.rs` + `method_registry.rs` + `generator.rs` 双轨硬编码维护债，一次性根治所有 P0 代码生成语法/语义缺陷，使导出的 `.code` 脚本能在游戏加载器中真实运行。

---

## 1. 阶段目标

1. 用**声明式 API 签名表**收敛 140+ 个标准函数与对象方法调用，不再为底层游戏 API 持续扩张 `NodeType` 与手写 `match` 分支。
2. 彻底根治 2026-11-30 审计发现的全部 P0 编译器缺陷（位置参数 vs 命名参数、非法 `[...]`/`{...}` 字面量、Vector `.x/.y/.z`、25+ 错误方法名、表达式与控制流语义错误）。
3. 补齐跨 `.code` 文件的工程级符号校验与黄金快照集成测试。

---

## 2. 核心工作包（高层清单）

### M2.1 声明式 `ApiCatalog` 与参数传递形态（`ArgStyle`）
- 冻结 `NodeType` 底层原子节点无序扩张。
- 为参数定义引入传递形态元数据：`Positional`（进 `_args`）、`Named`（`key=value`）、`VariadicPositional`（变长位置参数）、`ExpandedNamedMap`（透传命名参数表），外加空可选参数省略策略。
- 将 `generator.rs` 中 140+ 个普通 B 类函数分支坍缩为统一的声明式调用发射器，一次修复 ~80+ 个需要位置参数的官方函数（`Global` / `Local` / `Sin`..`Vector3*` / `AddCurrentRP` / `SetAction` / `CreateGallery` 等）。
- 对齐签名错配节点：`CreateMessengerChat`（全小写命名参数）、`DropItem` / `PlaySoundEffect` / `CreateInteractArea`（`x/y/z`）、`CreateList`、`Format`、`SubString`、`GetFiles`、`SetStage`、`OwnCosplay`、`CreateNPC`、`CreateInput`、`ListInsert`/`ListRemove`、`NPCWarp`/`NPCAddWaypoint`。

### M2.2 重写 `method_registry.rs` 与 `CallMethod` 统一
- 清除 `src/api/method_registry.rs` 中 9 个对象的 `.Destroy()` 及 25+ 个不存在/错误的方法名（涵盖 `Thread`、`Zone`、`Audio`、`Text`、`MissionPanel`、`MissionMenuItem`、`MessengerChat`、`Gallery`、`Input`、`InteractArea`、`Area`、`NPC`），严格对齐 `docs/documentation.html` 官方方法表。
- 将 `CallMethod` 参数 `thread` 改名为 `object`（同步 `definitions.rs` / `generator.rs` / `properties.rs` / 测试），剥离字面量引号并按签名区分位置参数与命名参数。
- 按声明式表或专用节点落地 `AGENTS.md` 第 10 章 `MissionPanel` / `MissionMenuItem` 需求（禁止输出 `[...]` 字面量，改用 `Color(...)` / `CreateList(...)`）。

### M2.3 字面量、C 类表达式与 A 类控制流 P0 修复
- **重写 `format_literal`**：彻底淘汰非法 `[...]` 与 `{...}`，按 `ParamType` 生成 `CreateList(...)` / `Vector(...)` / `Quaternion(...)` / `Color(...)`；补齐字符串转义（`\"` / `\\` / `\n`）与一元负号括号保护 `(-x)`。
- **修复 C 类表达式**：
  - `BreakVector` 与动态 `CreateArea` 改用 `.x` / `.y` / `.z`（不再用 `[0]/[1]/[2]`）；
  - `MakeVector` / `GetPosition.out_position` 输出 `Vector(...)` / `CreateList(...)`；
  - `CheckCosplay` 改用 `_state.Cosplay["<id>"] == true`（不再输出裸 `Cosplay_xxx`）；
  - `CheckEquipment` 改用 `_state.AdultToys.X == true`（补齐 `PistonFuta`）；
  - `GetPosition.out_stage` / `Goto.out_label` 保留字符串引号；`CheckCondition` 剥离变量名引号；
  - 补齐 `GetLanguage` / `GetEvent` / `GetType` / `Color` / `Vector` / `Quaternion` 在 `evaluate_data_output` 中的分支，修复 `Range` 在 Flow 模式下的输出。
- **修复 A 类细节**：
  - `Return` 改为发射 `return [expr]` 并接入 `resolve_param_opt`（支持 Data 连线）；
  - `Goto` 修复读取 `"args"` 与定义 `"params"` 的错配，展开为命名参数；
  - `CallFunction` 补齐 `out_result` 赋值与动态函数名分派；
  - `Translate` 消除重复生成两行问题；
  - `For` 支持自定义循环变量名并避免空循环体报错；
  - `CreateArea.compass` 布尔值与文件名区分。

### M2.4 端口类型修正与工程级跨文件校验
- `GetSettings` / `GetMods` 端口类型由 `Object` 修正为 `List`；`Global` / `Local` 放宽为 `Object` / 任意值传递。
- `src/project.rs` 允许打开无 `meta.json` 的外部 CM2 工程（游戏加载器层面可选）。
- 建立跨 `.code` 文件的全局标签与函数符号表，支持跨文件 `Goto` / `CreateThread` / `CreateListener` / `CallFunction` 引用校验（区分跨文件可解析引用与真正悬空的引用）。

### M2.5 黄金快照集成测试
- 新增覆盖完整真实任务结构（顶层初始化 + 函数库 + 线程状态机 + 每帧 Listener `_timediff` + `CreateCondition` + `MissionPanel` + `List` 操作 + `RawCode`/`Expr` 逃生舱）的端到端 `.code` 生成快照测试。

---

## 3. 验收门槛

- 所有导出的 `.code` 样本经语法规则核查无非法 `[...]`/`{...}`/`//` 注释、无错误命名参数、无不存在的方法调用；
- `cargo test` 全套（含新增黄金快照与跨文件校验测试）通过，`cargo clippy --lib` 0 warnings。
