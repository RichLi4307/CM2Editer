# CM2Editer

<p>
  <img src="https://github.com/RichLi4307/CM2Editer/actions/workflows/rust.yml/badge.svg" alt="Rust CI">
  <img src="https://img.shields.io/badge/rust-2024_dea584?logo=rust&logoColor=white.png" alt="Rust">
  <img src="https://img.shields.io/badge/tests-278%20passed-brightgreen.png" alt="Tests">
  <img src="https://img.shields.io/badge/architecture-v3_rebuilding-blue.png" alt="Architecture">
  <img src="https://img.shields.io/badge/license-MIT-blue.png" alt="License">
</p>

CM2Editer 是为游戏 **Secret Flasher Manaka** 的 **Custom Missions 2**（v2.2.1）模组加载器打造的可视化任务脚本编辑器，目标是让非专业程序员和进阶 Mod 作者都能更便捷、有条理地开发与导出原生 `.code` 任务脚本。

## 当前重构阶段（v3 推倒重来）

在完整审计官方 API 文档（`docs/documentation.html`）与 112 个真实社区/官方 `.code` 脚本后，项目决定**放弃基于过时理解的 v2.0 结构，开启 v3 推倒重来架构**，分三个阶段推进：

1. **M1 — 纯 Rust 后端内核、中层积木基础与黄金标准**（[TODO_M1_graph_kernel.md](docs/TODO_M1_graph_kernel.md)）：
   - ✅ **M1.1–M1.5 已完成并通过两轮红队审计**：权威 `.code` AST 与发射器（`src/code_gen/{ast,emitter}.rs`）、单一声明式官方 `ApiCatalog`（`src/api/catalog/`）、v3 `MissionModule` 图内核与结构化 `GraphValidator`（`src/graph/v3/`）、AST 降级编译器（`src/code_gen/lower.rs`）。
   - 🔄 **M1.6–M1.7 进行中**：正在收口 `ProjectV3` 与黄金快照基础阻塞（**M1.6b**），并将接续补齐积木式表达槽、块级作用域变量表与编译器宏降级接口（**M1.7**），为前端与游戏逻辑预制模板筑牢底座。
2. **M2 — 标杆调研 + Tauri v2 / React Flow 桌面前端重建**（[TODO_M2_api_and_compiler.md](docs/TODO_M2_api_and_compiler.md)）：
   - 告别旧 `egui` 即时模式原型，采用 **Tauri v2（Rust 后端）+ React / TypeScript + Tailwind CSS + React Flow (`@xyflow/react`) + CodeMirror 6** 重建现代化桌面编辑器（开机前须完成 **M2.0** 积木/流编排产品选型拍板）。
3. **M3 — 预包装游戏逻辑模板库与智能编辑增强**（[TODO_M3_macro_lowering.md](docs/TODO_M3_macro_lowering.md)）：
   - 基于 M1.7 预留的宏降级接口，把延时等待、区域持续暴露进度条、聊天按钮分支等高频游戏机制封装为开箱即用的预制积木，并在 CodeMirror 6 中提供 `_state.*` 与变量自动补全。

> **仓库过渡说明**：当前 `src/api/catalog/`、`src/graph/v3/`、`src/code_gen/{ast,emitter,lower}.rs`、`src/serializer/v3.rs`、`src/project_v3.rs` 为活跃 v3 后端内核；旧 v0.3 `egui` 原型与旧 v2 模块暂封存保持编译通过，将在 M2 切换前端时退场。

## 核心能力（v3 后端内核已具备）

- **100% 合法的 `.code` 语法发射**：严格 Tab 缩进、`#` 注释、字符串转义、一元负号 `(-x)` 保护、无 `[...]`/`{...}` 字面量、无冗余 `_result = null`。
- **精确对齐官方 API 签名**：`ApiCatalog` 完整区分位置参数（`_args`）、命名参数、变长位置参数与透传映射参数，剔除全部捏造 API（`Wait` / `WaitForFinish` / `.Destroy()` 等）。
- **第一公民任务状态机（`MissionFlow`）**：支持顶层无标签 `init` 初始化、多阶段嵌套 `PhaseBlock`、`Local(...)` 作用域隔离、每帧监听器与 `EventListener`、跨阶段 `Goto`、以及纯函数库。
- **双逃生舱兜底**：支持内联 `.code` 表达式与多行 `RawCode` 代码片段，不拖累重度模组表达力。
- **多文件工程与领域数据资产**：支持无 `meta.json` 外部 CM2 工程、跨 `.code` 文件符号表校验，并保留 `assets/` 下的思源黑体、7 类命名空间数据（含 cosplay 中文翻译）、场景坐标预设与三语 i18n 数据。

## 环境与常用命令

- **环境要求**：Rust 工具链（stable，2024 Edition）；主要开发平台为 Windows（M2 起前端将引入 Node.js / pnpm + WebView2）。
- **常用命令**：
  ```bash
  # 编译检查
  cargo check

  # 运行全量单元测试与集成测试（含 v3 黄金快照）
  cargo test

  # 静态检查（要求 lib 0 warnings）
  cargo clippy --lib

  # 运行当前封存中的 v0.3 egui 旧原型（待 M2 替换为 Tauri v2）
  cargo run
  ```

## 项目结构

```text
CM2Editer/
├── Cargo.toml
├── AGENTS.md                   # v3 AI 开发约束、模块边界与 .code 陷阱指南
├── README.md
├── CHANGELOG.md
├── assets/                     # 字体、命名空间 JSON、坐标预设、三语 i18n
├── docs/                       # 分阶段规划、官方 API 知识库、示例与审计记录
│   ├── TODO.md                 # 总路线图与工作日志
│   ├── TODO_M1_graph_kernel.md # M1 详细工程计划（v3 内核与积木基础）
│   ├── TODO_M2_api_and_compiler.md # M2 框架规划（M2.0 调研 + Tauri/React 前端）
│   ├── TODO_M3_macro_lowering.md   # M3 框架规划（预制游戏模板 + AST 降级）
│   ├── code_api_reference.md   # .code DSL 权威语法参考
│   └── kb/                     # 官方 documentation.html 分片知识库
├── src/
│   ├── api/catalog/            # [v3] 单一声明式官方 API 目录
│   ├── graph/v3/               # [v3] MissionModule 图抽象模型与校验器
│   ├── code_gen/               # [v3] ast.rs / emitter.rs / lower.rs / formatter.rs
│   ├── serializer/v3.rs        # [v3] JSON v3.0 序列化
│   ├── project_v3.rs           # [v3] 多文件工程管理与导出
│   └── ...                     # 旧 v2/egui 封存模块（待 M2 退场）
└── tests/                      # 集成测试（含 tests/v3_golden_snapshots.rs）
```

## 文档导航

- [AGENTS.md](AGENTS.md)：v3 开发约束、模块单向依赖、`.code` 语义陷阱与交付规范
- [docs/TODO.md](docs/TODO.md)：总进度路线图与工作日志
- [docs/TODO_M1_graph_kernel.md](docs/TODO_M1_graph_kernel.md)：M1 工程计划（纯后端内核 + M1.6b/M1.7 细化）
- [docs/TODO_M2_api_and_compiler.md](docs/TODO_M2_api_and_compiler.md)：M2 框架（M2.0 标杆调研 + Tauri v2/React Flow 前端）
- [docs/TODO_M3_macro_lowering.md](docs/TODO_M3_macro_lowering.md)：M3 框架（预制游戏逻辑模板库）
- [docs/code_api_reference.md](docs/code_api_reference.md)：`.code` DSL 权威语法参考
- [docs/json_schema.md](docs/json_schema.md)：JSON 格式文档（待 M1.7.4 升级为 v3.0）

## 说明

> **本编辑器是第三方社区作品，和官方没关系。**

CM2Editer 是独立维护的社区工具，用于辅助 **Secret Flasher Manaka**（SheableSoft）的 **Custom Missions**（Crisp2002）模组脚本开发。本项目源代码不包含任何游戏本体或加载器二进制文件，仅依据公开 API 文档与社区公开示例生成兼容的 `.code` 文本脚本。

## 致谢

- **夕拾酒** — 阐明了 `.code` 的类 Python 语法与 Thread/Listener/Goto 状态机工作流，为代码生成器重构提供了关键指导。

## 许可证

本项目采用 [MIT License](LICENSE) 开源。Copyright (c) 2026 RichLi4307.
