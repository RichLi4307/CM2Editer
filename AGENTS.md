# AGENTS.md — CustomMissions2 流编辑器 AI 开发指南

> 版本：v4.0-v3-architecture
> 用途：AI Agent 开发本项目的核心约束、背景知识与文档地图。请先读“0. 文档查阅指南”，再按需查后续章节。
> 语言：Rust（2024 Edition）
> 架构路线：**v3 推倒重来架构** — 纯 Rust 后端内核（M1）+ Tauri v2 / React / TypeScript / `@xyflow/react` / CodeMirror 6 桌面前端（M2 起实施）。
> 过渡声明：仓库中旧版 v2/egui 代码当前处于**只读封存态**（仅维持编译通过，待 M2 切换前端时退场），严禁在封存模块上继续开发新功能；旧版 v1/v2/egui 设计文档已归档至 `docs/archive/`。

---

## 0. 文档查阅指南

> 规则：**如果来源之间冲突，按本文件的“置信上下级”取信高优先级来源。**

### 0.1 文档位置总览

```text
CM2Editer/
├── AGENTS.md                           # 本文件：AI 开发约束、v3 模块边界、文档地图与置信等级
├── README.md                           # 项目简介、v3 架构现状、构建运行
├── CHANGELOG.md                        # 变更日志
├── docs/
│   ├── TODO.md                         # 总路线图、当前基线、待办与工作日志
│   ├── TODO_M1_graph_kernel.md         # M1 工程计划：v3 纯后端内核（含 M1.6b 阻塞与 M1.7 细化计划）
│   ├── TODO_M2_api_and_compiler.md     # M2 框架规划：M2.0 标杆调研 + Tauri v2 / React Flow 前端
│   ├── TODO_M3_macro_lowering.md       # M3 框架规划：预包装游戏逻辑模板 + AST 降级
│   ├── code_api_reference.md           # .code DSL 权威参考（已依据官方 HTML 与 112 真实模组纠偏）
│   ├── json_schema.md                  # JSON Schema（⚠️ 当前尚为 v2.0 草案，将在 M1.7.4 升级为 v3.0 权威契约）
│   ├── analysis_mission_panel_workflows.md # MissionPanel / MissionMenuItem 真实业务流逆向参考
│   ├── hotkey_management.md            # 快捷键参考（旧 egui 参考）
│   ├── i18n.md                         # 多语言设计参考（`assets/i18n/` 数据结构沿用）
│   ├── kb/                             # 官方 documentation.html 的 Markdown 分片知识库
│   │   ├── INDEX.md                    # 知识库总索引
│   │   ├── README.md                   # 分片列表与 HTML->MD 转换失真说明
│   │   └── documentation_part_*.md     # 官方文档分片
│   ├── documentation.html              # 原始官方英文 HTML（API 最终权威）
│   ├── documentation_zh.html           # 社区中文版 HTML（存在已知缺节与错译，辅助参考）
│   ├── examples/                       # 112 个真实社区/官方 `.code` 任务样本（排查用，不含 simple_mission）
│   ├── audit/                          # 红队代码审计报告落盘目录（本地审计记录）
│   └── archive/                        # 已归档的历史文档（v1/v2/egui，低置信）
└── src/                                # 源代码：运行时真相
```

### 0.2 置信上下级（冲突时取优先级高的）

| 优先级 | 来源 | 置信说明 |
|--------|------|---------|
| 1（最高） | `src/` v3 活跃源代码 | 运行时真相。任何文档与代码冲突，以 v3 源码为准（封存的旧 v2 代码除外）。 |
| 2 | `AGENTS.md`（本文件） | 项目级硬约束：Rust 规范、过渡期隔离边界、单向依赖、错误处理、交付与 Git 规则。 |
| 3 | `docs/documentation.html` 与 `docs/kb/documentation_part_*.md` | 官方游戏 API 文档，定义 `.code` 加载器语义。`ApiCatalog` 与 AST/Emitter 必须与之严格一致。 |
| 4 | `docs/code_api_reference.md` | 已纠偏的 `.code` DSL 权威语法速查（含位置/命名参数、作用域、无阻塞原语等实证规则）。 |
| 5 | `docs/TODO_M1_graph_kernel.md` 等分阶段规划 | 当前 v3 内核的架构设计与接口演化目标。 |
| 6 | `docs/kb/INDEX.md` | 快速定位官方文档主题所在分片。 |
| 7 | `docs/json_schema.md` | ⚠️ 当前文件仍记录旧 v2.0 结构，M1.7.4 升级为 v3.0 前请以 `src/serializer/v3.rs` 与 `src/graph/v3/` 为准。 |
| 8（最低） | `docs/archive/` | 已归档的 v1/v2/egui 历史文档（`ui_design_spec.md`、`node_types.md`、`architecture_evaluation.md` 等），仅作历史追溯。 |

### 0.3 按任务查文档

- **修改/新增官方 API 签名或对象方法**：`docs/documentation.html` / `docs/kb/` → `docs/code_api_reference.md` → `src/api/catalog/{types,global,game,objects}.rs`。**禁止**去改已封存的旧 `src/api/definitions.rs` 或 `method_registry.rs`。
- **修改 v3 图模型、校验或序列化**：`docs/TODO_M1_graph_kernel.md` → `src/graph/v3/`、`src/serializer/v3.rs`、`src/project_v3.rs`。
- **修改 `.code` AST、发射器或降级编译器**：`docs/code_api_reference.md` → `docs/documentation.html` → `src/code_gen/{ast,emitter,lower}.rs`。
- **做产品/UI/M2 规划调研**：`docs/TODO_M2_api_and_compiler.md`（M2.0 标杆调研门禁）与 `docs/TODO_M3_macro_lowering.md`；`assets/namespaces/`、`assets/i18n/` 与 `docs/archive/ui_design_spec_20261201_v2archive.md` 仅作领域数据与交互参考。

### 0.4 知识库使用说明

`docs/kb/` 是从 `docs/documentation.html` 拆分的官方文档 Markdown 版，供快速检索：
- `documentation_part_001.md`：目录 / 前言
- `documentation_part_002.md`：API > General（文件结构、类型、全局/局部变量、操作符、控制流、函数调用）
- `documentation_part_003.md`：Functions（游戏函数、图形、音频、数学/向量、字符串、文件）
- `documentation_part_004.md`：Objects（18 类官方对象 + `Common` 方法、Thread / Listener / EventListener）
- `documentation_part_005.md`：Inter-Mod Tutorial（含 C# `_args` 与命名参数底层机制）
- `documentation_part_006.md`：Appendix（示例实现、游戏常量、Condition Types、`_state` 全结构）

> **注意**：`docs/kb/` 转换自 HTML，代码块中的 `#` 注释符号因 CSS 伪元素而丢失（`__args_` / `__eventdata_` 等斜体下划线碰撞已于 `e1f0dd0` 修复）。遇到任何疑难写法，务必回查 `docs/documentation.html` 原文。

---

## 一、项目背景与 v3 核心架构

我们在开发一个面向 **Secret Flasher Manaka — Custom Missions 2**（v2.2.1）的**可视化任务脚本编辑器**。

- 目标用户：游戏 Mod 作者（非专业程序员为主，同时兼顾希望清晰组织大型工程的进阶作者）
- 输出格式：工程文件夹（可选 `meta.json` + 多个 `.code` + 内部 `.cm2editor/*.code.json`）→ 游戏加载器读取
- 技术栈：
  - **后端内核（Rust 2024 Edition）**：图抽象层、校验器、单一声明式官方 API 目录、`.code` AST 与降级编译器、JSON v3.0 序列化、多文件工程管理；
  - **桌面前端（M2 起实施）**：**Tauri v2 + React / TypeScript + Vite + pnpm + Tailwind CSS + React Flow (`@xyflow/react`) + CodeMirror 6**。
- 许可证：MIT

### 1.1 过渡期代码地图（活跃 v3 代码 vs 封存 v2 代码）

在 M2 正式切换到 Tauri v2 前端之前，仓库处于增量重构过渡期，必须严格遵守以下文件边界：

| 状态 | 路径 | 职责与约束 |
|---|---|---|
| **v3 活跃（可演进）** | `src/api/catalog/` | 单一声明式官方 API 与对象方法目录（含 `ArgStyle`、强类型默认值、枚举表） |
| **v3 活跃（可演进）** | `src/graph/v3/` | v3 `MissionModule`、`NodeKind`（冻结底层枚举膨胀）、Tagged `ParamValue`、`GraphValidator`、`ProjectSymbolTable` |
| **v3 活跃（可演进）** | `src/code_gen/{ast,emitter,lower,formatter}.rs` | `.code` 权威 AST、Tab/`#` 发射器与 `MissionModule → CodeAst` 降级编译器 |
| **v3 活跃（可演进）** | `src/serializer/v3.rs`、`src/project_v3.rs` | JSON `version: "3.0"` 序列化与多 `.code` 文件工程管理 |
| **共享保留** | `src/error.rs`、`src/settings.rs`、`src/api/{enums,namespace,coordinate}.rs`、`assets/` | 全局错误、用户设置与领域常量/命名空间/坐标/多语言数据资产 |
| **v2 封存（只读冻土）** | `src/graph/{container,edge,graph,node,types,validation}.rs`、`src/api/{definitions,method_registry,registry}.rs`、`src/code_gen/generator.rs`、`src/serializer/json.rs`、`src/project.rs`、`src/ui/`、`src/app.rs` | 旧版 v2/egui 代码。**禁止在其上开发任何新功能**；仅保持现有测试与编译不破，待 M2 切换前端时整体退场。 |

---

## 二、v3 领域模型（与 `.code` 官方语义对齐）

### 2.1 `.code` 执行模型核心事实

- **顶层可执行 + 多文件合并**：顶层语句可直接顺序执行且与顶层标签自由混排；工程内所有 `.code` 文件加载时合并为单一脚本（不应依赖文件合并顺序），共享全局标签与顶层变量命名空间。`main:` 不是强制入口名。
- **`MissionModule` 与 `MissionFlow`**：
  - `init`：模块顶层 0 缩进初始化流（不带标签头）。
  - `flows: Vec<MissionFlow>`：并发状态机。编译为顶层 `var = CreateThread("flow_name")` + 外层主标签（`Local("thread", _this)` + `Local(...)` 共享变量 + `init_body` + 嵌套监听器 + 缩进嵌套的阶段子标签 `PhaseBlock`）。
  - `functions: Vec<FunctionBlock>`：独立可复用函数/通用回调标签（**不**生成 `CreateThread`，也**不**插入 `thread = _this`）。
  - `listeners: Vec<ListenerBlock>`：每帧回调（`CreateListener` / `CreateListenerLocal`）或事件回调（`CreateEventListener` / `CreateEventListenerLocal`，`SetEvent` 时立即同步触发，注入 `_eventdata` / `_eventname`）。
- **`Goto` 语义**：`thread.Goto("phase")` 安排目标标签在**下一帧**运行一次，并**销毁旧同级上下文及其对象引用**（不会立刻中止当前块其后语句）。因此嵌套阶段内的局部对象可自动释放，跨阶段持久对象需通过 `Local(...)` 保存在外层主标签作用域。
- **无阻塞原语与 `.Destroy()`**：官方 `.code` **不存在** `Wait()`、`WaitForEvent()`、`Thread.WaitForFinish()`、`Foreach()` 或任何对象的 `.Destroy()`。延时依赖 `Listener + _timediff + Goto`；对象销毁靠引用计数归零（置 `null` 或作用域退出）。

### 2.2 数据类型

官方 `.code` 只有 **5 种基本类型**（内置常量 `true`、`false`、`null`，无 `nil`）：
- `Number`（整数或浮点）
- `String`（双引号字面量，支持 `\"`、`\\`、`\n`）
- `Boolean`
- `List`（0 基数组与字符串键字典的混合体；`_state` / `_save` / `_settings` / `_mod` / `_mods`、以及 `Vector` / `Quaternion` / `Color` 底层均为 `List`）
- `Object`（游戏对象引用，如 `Thread`、`Area`、`Zone`、`NPC`、`MissionPanel`、`MessengerChat` 等）

---

## 三、开发约束（必须遵守）

### 3.1 代码规范

```rust
// 1. 所有错误用 Result<T, FlowError> 处理，禁止 unwrap / expect（Cargo.toml 已设为 deny）
let value = map.get("key").ok_or_else(|| FlowError::NodeNotFound("key".to_string()))?; // ✅

// 2. 公共 API 必须写文档注释（///）
/// 验证单个模块图并返回结构化诊断报告
pub fn validate_module(module: &MissionModule, catalog: &ApiCatalog) -> ValidationReport { ... }

// 3. 禁止 unsafe 代码
// 4. 使用 Rust 2024 Edition（以 Cargo.toml 为准）
// 5. 核心后端数据结构必须 derive Clone, Debug, PartialEq, Serialize, Deserialize（适配 M2 Tauri v2 IPC）
// 6. 函数参数优先用 &str 而非 String，返回优先用 String
// 7. 集合类型优先用 HashMap / BTreeMap / Vec，避免 LinkedList
// 8. 单元测试必须放在模块末尾的 #[cfg(test)] mod tests 中
```

### 3.2 v3 模块单向依赖边界

```text
api::catalog (+ enums / namespace / coordinate)   → 静态官方签名与领域常量，不依赖其他业务模块
       ↑
graph::v3                                         → v3 图模型、Tagged ParamValue、GraphValidator、ProjectSymbolTable
       ↑
serializer::v3                                    → JSON v3.0 读写（严禁在生产代码中依赖 api::*）
code_gen::{ast, emitter, lower, formatter}        → .code AST、权威发射器与声明式降级编译器（依赖 graph::v3 + api::catalog）
       ↑
project_v3                                        → 多 .code 工程管理、可选 meta.json、导出（依赖 graph::v3 + serializer::v3 + code_gen + api::catalog）
       ↑
（M2 起）Tauri v2 IPC + frontend/                 → React / TypeScript / @xyflow/react / CodeMirror 6
```

**禁止循环依赖**：
- `api::catalog` 不能依赖 `graph`、`serializer`、`code_gen`、`project_v3`
- `graph::v3` 不能依赖 `serializer`、`code_gen`、`project_v3`
- `serializer::v3` 不能依赖 `api`、`code_gen`、`project_v3`
- `code_gen` 不能依赖 `project_v3` 或任何前端/UI 模块

### 3.3 错误处理策略

| 场景 | 处理方式 |
|---|---|
| 用户编辑操作 / API 调用 | 返回 `Result<T, FlowError>`，禁止静默吞错或撕裂内存状态 |
| 工程加载 / 保存 / 导出 | 返回 `Result`，严禁覆写未图化的手写 `.code` 原文 |
| 图与跨文件验证 | `GraphValidator` 返回结构化 `ValidationReport`（错误码 + 位置 + 修复提示），供前端批量展示 |
| 内部不变量 | 使用 `debug_assert!`，Release 模式不 panic |

---

## 四、JSON v3.0 契约与工程文件夹结构

- **JSON 格式版本**：v3 启用 **`version: "3.0"`**（结构为 `{ "version": "3.0", "module": MissionModule, "meta": {...}, "viewport": ViewportV3 }`），不兼容 `1.0`/`2.0` 旧图档（返回 `FlowError::VersionMismatch`）。待 M1.7.4 完成中层表达补强后，将同步定稿 [docs/json_schema.md](docs/json_schema.md)。
- **工程文件夹结构**：
  ```text
  MyMission/
  ├── meta.json                    # 对游戏加载器可选；含 title/description（支持单字符串或多语言对象）与 settings
  ├── main.code                    # 生成或手写的 .code 脚本（合并入全局命名空间）
  ├── common.code                  # 可选：公共函数/通用监听器模板
  ├── Images/                      # 可选：图片资源（export 时保留）
  └── .cm2editor/                  # 编辑器内部工程目录（*.code.json；export 时必须排除）
  ```
- **手写兼容红线**：对于外部打开或手写修改过的 `.code` 文件（`code_text_dirty == true`），禁止在未图化状态下生成空 `.code.json` 或覆盖磁盘原代码。

---

## 五、测试要求

- 每个模块必须包含单元测试，并在交付前全量通过 `cargo test` 与 `cargo clippy --lib`（0 warnings）。
- 黄金快照夹具放在 `tests/fixtures/v3_golden/`（`*.v3.json` + `*.golden.code`），集成测试必须走完整链路：`读取 JSON v3.0 -> 反序列化 -> 工程级校验 -> 编译 .code -> 精确比对 .golden.code + JSON 往返`。
- 禁止用 `RawCode` 塞入主体逻辑绕过黄金快照验收；测试中不得依赖真实固定用户路径，使用 `tempfile` 创建临时目录。

---

## 六、`.code` 语言核心陷阱（避免踩坑）

1. **不要假设节点有固定数量端口** — `ApiCall` / `MethodCall` 端口由 `ApiCatalog` 与重载动态决定，变长参数如 `CreateList` / `Format` / `Min` / `Max` 需按 `VariadicPositional` 处理。
2. **`List` 既是数组也是字典** — 内部键始终为字符串，整数索引自动转换；`Count()` 只计从 0 开始的连续数字索引，删字典键用 `list[key] = null`，`Remove(index=..., count=...)` 仅按数字索引删并前移。
3. **`Goto` 不是函数调用** — 它是**下一帧生效**的状态跳转，切换时会**销毁旧同级上下文及其对象引用**（且**不会立刻中止当前块剩余语句**）；跨阶段保留状态需靠 `Local(...)` 保存在父级标签或全局作用域。
4. **`Listener` 每帧运行（不是每秒）** — 且 `CreateListener` 绑**定义处**词法作用域（引用计数销毁），`CreateListenerLocal` 绑**调用处**作用域（父作用域销毁时强制销毁）；`EventListener` 在 `SetEvent` 时**立即同步执行**，注入 `_eventdata` 与 `_eventname`。
5. **`_state` 只读** — 每帧前刷新一次，同帧内通过 API 修改的值不会立即反映到 `_state`。
6. **参数传递形态（`ArgStyle`）分离** — C# 引擎把无名位置参数放入 `_args`、命名参数直接按名绑定（不进 `_args`）；官方签名未写 `name = ` 的参数必须按位置传参，不可擅自加上 `key=`。
7. **同项目线程共享顶层/全局作用域且普通赋值向上透写** — 子作用域直接写 `x = v` 遇到外层已有同名变量会直接改写外层变量；隔离同名变量必须用命名参数或显式 **`Local("x", v)`**，在函数内建全局变量用 **`Global("x", v)`**。`SetEvent`/`GetEvent` 主要用于跨项目/跨 Mod 通信。
8. **无 `[...]` / `{...}` 字面量，注释仅 `#`** — `.code` 不支持数组/字典字面量（必须用 `CreateList(...)` / `Vector(...)` / `Quaternion(...)` / `Color(...)`）；注释符号为 `#`，`//` 是整数除法运算符；字符串内只确保支持 `\"` / `\\` / `\n`。
9. **官方无阻塞原语与 `.Destroy()` 方法** — `.code` 不存在 `Wait` / `WaitForEvent` / `Thread.WaitForFinish` / `Foreach` 及 `.Destroy()`；延时靠 `Listener + _timediff + Goto`，销毁靠置 `null` 或上下文退出使引用计数归零。
10. **区分 `CreateCondition` 模板 Token 与 `.code` 表达式** — `Cosplay_xxx` / `IsDayTime` / `FPCamera` 仅用于 `CreateCondition("...")` 字符串内；直接写 `.code` 表达式必须用 `_state.Cosplay["<id>"] == true`、`_state.DayTime`、`_state.FirstPerson`（`_state.Bodypaint` 为数值型）。
11. **`_state.AdultToys` 键存在 ≠ 已装备** — 键存在仅表示“拥有”，布尔值 `== true` 才表示“已装备”；手铐佩戴状态应查 `_state.Handcuffs.State`（`Handcuffs.Type` 缺省为 `"None"`，无 `nil`）。
12. **`Return` 与 `return`** — 官方支持 `return` / `return expr` 提前退出函数并隐式设 `_result`；未设置时 `_result` 默认 `null`，不要在标签末尾追加冗余 `_result = null`。
13. **一元负号防御 `(-x)` 与官方性能提示** — 为避开解析怪癖，负数常量/取负建议加括号 `(-1)`；`if cond`（无外层括号）快于 `if (cond)`，`list.a` 快于 `list["a"]`，`list["0"]` 快于 `list[0]`。
14. **嵌套标签可同名遮蔽，并非全局唯一** — 不同 `MissionFlow` / 阶段下允许存在同名的嵌套子标签/局部监听器（如 `waitforbutton`），仅顶层标签与顶层句柄变量要求工程内全局唯一。
15. **特殊节点与逃生舱边界** — `Comment` / `Group` 不参与拓扑与代码生成；`ParamValue::Expr` 与 `RawCode` 作为 100% 表达力逃生舱不得滥用于绕过常规校验或黄金快照验收。

---

## 七、交付与维护规则

### 7.1 每次交付必须做的事

1. **更新 `CHANGELOG.md`** — 每次功能/文档交付后在 `## [Unreleased]` 顶部追加条目。
2. **更新 `docs/TODO.md` 与对应阶段 TODO** — 勾选已完成项 ✅，追加工作日志条目（日期 + 任务编号 + 说明 + 状态）。
3. **`cargo test` 与 `cargo clippy --lib` 过线再 commit** — 全量单元测试与集成测试必须全部通过，`cargo clippy --lib` 保持 0 warnings（仅允许既有的测试/环境无关提示）。
4. **任何任务完成后必须提交一次 commit** — 不要留下未提交的计划内改动（注意：本地未跟踪的 `docs/audit/` 审计目录按需保持原样，不随意夹带提交）。
5. **commit message 用中文前缀** — 格式 `<类型>: <简要描述>`，例如：`新增: v3 .code AST 与权威代码发射器`、`修复: ProjectV3 保存防丢失`、`文档: 升级 AGENTS.md 至 v3 架构`。类型可选：新增/修复/文档/重构/测试/杂项。
6. **存在任何未提交更改时，禁止恢复记录** — 若 `git status --short` 显示未提交源码改动，不得执行 `git checkout -- <file>`、`git reset --hard`、`git restore` 或任何会覆盖工作区文件的 Git 操作。必须先让用户确认或 commit 当前更改。

### 7.2 重要文档归档

重大重构前后，将旧版文档归档到 `docs/archive/`，命名格式 `{文件名}_{YYYYMMDD}_{说明}.{ext}`。

> **注**：关于 `MissionPanel` / `MissionMenuItem` 的真实模组生命周期模式与方法清单，详见 [docs/analysis_mission_panel_workflows.md](docs/analysis_mission_panel_workflows.md)；在 v3 架构中，对象方法统一通过 `ApiCatalog` 收录并在 `MethodCall` 节点使用，未来高频面板流模板将在 M3 统一预包装，不再沿用旧 v2 的 15 节点手写方案。
