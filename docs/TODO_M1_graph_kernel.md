# M1 阶段工程计划（v3 推倒重来）：图内核 + 声明式 API + `.code` AST 编译器 + 积木/宏中层底座

> **阶段定位**：M1 / 三阶段推倒重来第一阶段  
> **当前进度**：M1.1–M1.7b ✅ 全部开发、红队 P1 收口与自测均已完成（302 passed / 0 failed，v3 Clippy 0 warnings）；待快速复核后正式解锁 M2.0/M2。  
> **架构宣言**：**不适配基于过时理解设计的 v2.0 结构**，JSON 直接启用 **`version: "3.0"`**；同时确保后端不只是“简陋汇编器”，而具备支撑「积木式交互 + 预包装游戏模板」的中层扩展基础。

---

## 1. 阶段目标与推倒重来边界

### 1.1 彻底推倒重写清单 vs 保留复用资产清单

| 类别 | 模块 / 文件 | 决策与理由 |
|---|---|---|
| **推倒重写** | `src/graph/v3/` | 废除旧 `ContainerGraph` / 188 变体 `NodeType`，构建 `MissionModule` + `~19` 个核心原语 `NodeKind` + 结构化 `GraphValidator` + `ProjectSymbolTable` |
| **推倒重写** | `src/api/catalog/` | 废除旧双轨 `definitions.rs` + `method_registry.rs`，合并为单一声明式 `ApiCatalog`（以 `docs/documentation.html` 为唯一依据） |
| **推倒重写** | `src/serializer/v3.rs`、`src/project_v3.rs` | 直接启用 JSON **`version: "3.0"`**，兼容无 `meta.json` / 混编外部 `.code` 工程 |
| **推倒重写** | `src/code_gen/{ast,emitter,lower}.rs` | 废除旧字符串拼接 `generator.rs`，新建 `.code` AST + 权威发射器 + 声明式降级编译器（M1.7 升级为带 `LoweringContext` 的可扩展管线） |
| **保留复用** | `assets/` | 保留思源黑体、7 个命名空间 JSON、坐标预设与 `assets/i18n/{zh,en,ja}.json` 领域数据资产 |
| **参考留档** | `src/ui/`（旧 egui 代码） | M2 前端已选定 **Tauri v2 + React/TS + React Flow + CodeMirror 6**，旧 `src/ui/` 仅作交互参考，不作为 v3 依赖 |
| **保留复用** | `src/error.rs`、`src/settings.rs`、`src/code_gen/formatter.rs` | 保留错误类型、用户设置与 Tab 缩进格式化器 |

### 1.2 M1 核心策略与边界

- **纯后端内核先行（零 UI 耦合）**：所有模型保持 `serde::Serialize` / `Deserialize` 友好，便于 M2 挂载 Tauri v2 `#[tauri::command]`。
- **M1 不做（Out of Scope）**：
  - 不适配 v2.0 JSON 或旧工程迁移；
  - 不搭建 Tauri v2 / React 前端（留 **M2**，且须先过 **M2.0** 标杆调研与 4 项积木产品拍板）；
  - 不在 M1 批量堆叠业务向预制模板（留 **M3**），M1.7 仅负责把 **中层表达槽** 与 **`LoweringContext` 宏降级接口** 立稳并用 1 个探针宏验证通过。

---

## 2. 已完成里程碑（M1.1 – M1.6）

### M1.1 工程备份、模块边界与 v3 内核骨架 ✅

- [x] 打 Git 备份标签 `backup/v2-final-before-v3`；
- [x] 确立单向依赖边界：`api::catalog` ← `graph::v3` ← `serializer::v3` & `code_gen::{ast,emitter,lower}` ← `project_v3`。

### M1.2 `.code` AST 与权威发射器（`src/code_gen/{ast,emitter}.rs`）✅

- [x] `CodeModule` / `CodeStmt`（含递归嵌套 `LabelDef`、`Assign`、`If`/`While`/`For`/`Break`/`Return`、`RawLines`、`Comment`、`BlankLine`）/ `CodeExpr` / `CallArg`；
- [x] `CodeEmitter` 锁死 Tab 缩进、`#` 注释、字符串转义、`(-x)` 负数保护、无 `[...]`/`{...}` 字面量、无冗余 `_result = null`、位置/命名参数混用与运算符优先级括号保护。

### M1.3 单一声明式 `ApiCatalog`（`src/api/catalog/`）✅

- [x] `ApiEntry` / `ApiParamSpec` / `ApiPortSpec` / `ArgStyle` / 强类型 `ApiDefaultValue`（`#[serde(tag = "kind", content = "value")]`）；
- [x] 收录全部 9 个 `GlobalState`、官方全局/游戏/数学/向量/字符串/文件函数与 `Common` + 18 类官方对象方法，清除 `.Destroy()` 与 25+ 捏造方法，修复全部已知签名与枚举缺失（含 `PistonFuta`、`MessengerChat.SetButtons()` 无参重载等）。

### M1.4 v3 图抽象模型与验证器（`src/graph/v3/`）✅

- [x] `MissionModule`（`init`、`flows: Vec<MissionFlow>`、`functions`、`listeners`）、`NodeKind`（19 个核心原语，含 `If.out_next`、`Goto` 非终结 `out_flow`、`StateQuery`、`RawCode`、`Macro` 占位）、Tagged `ParamValue`；
- [x] `GraphValidator` 与 `ProjectSymbolTable`：修复 `entry_node_id` 覆盖终止节点、合法标识符校验、词法作用域查重、双向 Kahn 环检测、分支支配数据流校验、跨文件句柄与标签冲突校验。

### M1.5 编译器核心（`src/code_gen/lower.rs`）✅

- [x] `lower_module_to_ast` / `compile_module` / `compile_module_with_symbols` 完整管线；
- [x] 支持 `Local("thread", _this)` 与 `Local(...)` 共享变量隔离、全分支 `init_body` 首跳判定、嵌套 `PhaseBlock` 与局部监听器、按 `ApiEntry.params` 声明顺序发射、重载消歧与分支 `bound_outputs` 隔离。

### M1.6 v3.0 序列化、工程管理与黄金快照初版（`0230f58`）✅（首轮落地，问题转入 M1.6b）

- [x] `src/serializer/v3.rs`（`GraphDocumentV3` `version: "3.0"`）与 `src/project_v3.rs`（`ProjectV3` / `CodeModuleFile`）；
- [x] `tests/v3_golden_snapshots.rs` + `tests/fixtures/v3_golden/`（合并清零 P2-1/P2-2/P2-3）。

---

## 3. 下一阶段详细工程计划：M1.6b（修阻塞）→ M1.7（补中层积木与宏底座，重立黄金标准）

### M1.6b 基础阻塞修复 ✅（已完成，1 P0 + 5 P1 全量关闭）

> 来源：`docs/audit/2026-12-01_m1_6_redteam_audit.md`。目标：先让工程文件读写、校验、导出与现有夹具无基础逻辑损坏，每项均已补充可复现单测/集成测试验证通过。

1. [x] **`P0-1` 保护未图化/外部 `.code` 原文不丢失（`src/project_v3.rs`）**：
   - 当 `module.code_text_dirty == true` 时，`save()` 不再新建或覆写空白 `.cm2editor/<name>.code.json`；
   - `ProjectV3::open` 若发现磁盘 `.code` 与图编译结果（规范换行后）不一致，保留磁盘 `.code` 原文并自动置 `code_text_dirty = true`；
   - 补齐 `open(external) -> save -> open -> save/export` 跨重启无损测试（含单元测试与 `v3_golden_snapshots.rs` 集成测试）。
2. [x] **`P1-1` `ProjectV3::update_module_graph` 事务化更新（`src/project_v3.rs`）**：
   - 改为先在候选工程符号表上执行 `GraphValidator::validate_module_with_symbols`（含 `ProjectSymbolTable` 冲突）与 `compile_module_with_symbols`，全部成功后才原子提交 `document.module`、`viewport`、`generated_code`、`code_text` 与 `code_text_dirty`，失败时不篡改内存状态、不写非法 `.code`。
3. [x] **`P1-2` 官方双形态 `MissionMetaV3`（`src/project_v3.rs`）**：
   - 解除对旧 `src/project.rs` `MissionMeta` 的依赖，新增 `MissionMetaV3`、`LocalizedText`（`#[serde(untagged)] Plain | ByLang`）与 `SettingV3`，兼容 `title`/`description`/`Setting.title`/`Enum.options` 双形态及 `extra` 未知扩展字段透传（实测通过 `docs/examples/Test/meta.json` 与 `MessengerExample/meta.json`）。
4. [x] **`P1-3` 防自嵌套导出与 Windows 大小写重名拦截（`src/project_v3.rs`）**：
   - `export()` 先规范化路径并拒绝目标目录位于 `self.root` 内部或等于 `self.root`；
   - `collect_module_stems`、`add_module` 与模块查询/更新统一使用 ASCII 大小写不敏感匹配。
5. [x] **`P1-4` 未知参数检查与重载消歧防反转（`src/graph/v3/{validation,mod}.rs`、`src/code_gen/lower.rs`）**：
   - 为命中 `ApiCatalog` 的 `ApiCall` / `MethodCall` 校验所有未知参数与非 `target` 多余数据端口，报 `UNKNOWN_PARAM`；
   - 导出并共享 `select_best_method_overload`，当 `provided_keys` 非空时禁止落入 0 参清空重载（如 `SetButtons()`），并在 `lower_method_call_expr` 加防御拦截。
6. [x] **`P1-5` 修复首轮黄金快照运行期逻辑硬伤（`tests/fixtures/v3_golden/`、`tests/v3_golden_snapshots.rs`）**：
   - 修正 Snapshot 3 将逐帧 `timer += _timediff` 与 `SetGaugeProgress` 移入 `watch.local_listeners`（`watch_tick`），并新增 `complete` 收尾阶段；
   - 修正 Snapshot 2 `step3b` 的 `gallery.Show()` 后挂接 `waitforconfirm` 局部监听器等待确认后再 `Goto("step4")` 并置空，并补齐 `chatoutput` 内 `delay` 局部监听器；
   - 补齐 Snapshot 1 `wait_listener` 的 `lastzone=zone` 透传、`generic_travellistener` 的 `elseif lastzone.Inside()` 恢复、`cp2` 隐藏旧区域，以及全量 4 组夹具节点的非零画布坐标与端到端非零坐标断言。

---

### M1.7 中层积木表达、宏降级接口底座与高质量黄金标准重建 ✅（开发与自测已完成，待终审放行）

> **为什么需要 M1.7**：M1.6 首轮黄金 JSON（109 节点）暴露出当前模型偏“简陋汇编”——只用了 8 条 Data 边却有 91 处无校验手写 `Expr`（62 处裸变量名 + 29 处日常运算/属性访问），且 `BlockLowerer` 是封闭单块映射，无法支持未来把高频游戏逻辑预包装为可扩充模板。**本阶段只立中层骨架和接口，不批量堆游戏业务模板，也不重写前端 UI。**

#### M1.7.1 局部构造 `bind_local` 与局部回调 `PhaseBlock.local_functions`

- **涉及文件**：`src/graph/v3/{node,module,validation}.rs`、`src/code_gen/lower.rs`
- **具体改动**：
  1. **`bind_local` 结果局部绑定**：在 `Node` 上增加 `#[serde(default)] pub bind_local: bool`（仅对带 Flow 语义的调用节点——即 `is_flow == true` 的 `ApiCall` / `MethodCall` 以及 `SpawnThread` / `SpawnListener`——生效；`GlobalVar` / `LocalVar` 已自带作用域原语，纯数据节点 `is_flow == false` 走内联求值，均禁止或忽略 `bind_local`）：
     - 为 `true` 且存在 `result_var` 时，编译器生成 `Local("<var>", expr)`（替代裸赋值 `var = expr`），让 `MissionFlow.init_body` 可直接使用图形化 `ApiCall` 节点构造 `CreateMissionPanel()`、`CreateText()`、`CreateMessengerChat(...)` 等跨阶段对象，彻底告别在 `shared_vars` 硬写 `Expr` 字符串；
     - 在 `validation.rs` 校验：① `bind_local == true` 时必须配置合法 `result_var`；② `MissionFlow` 内部禁止 `bind_local` 使用保留句柄名 `"thread"`（防止覆盖 `Local("thread", _this)`）；③ 将 `init_body` 的 `bind_local` 变量纳入 `seen_flow_vars` 与 `shared_vars` 统一查重。
  2. **`PhaseBlock.local_functions`**：
     - 在 `PhaseBlock` 新增 `#[serde(default)] pub local_functions: Vec<FunctionBlock>`（用于阶段局部回调标签，如 `CreateGallery("gallery_callback")`）；
     - 编译时缩进嵌套在该阶段标签体内部（不注入 `Local("thread", _this)`），且内部控制流 `default_thread_expr` 继承所属 `MissionFlow` 的 `"thread"`（可安全读取 `shared_vars` 并用 `thread.Goto`）；随阶段 `Goto` 自然释放生命周期；
     - `GraphValidator` 将 `local_functions` 纳入同 `MissionFlow` 作用域查重（禁止与同阶段 `local_listeners`、同流内 `PhaseBlock` 及 `flow.local_listeners` 重名，防止遮蔽或劫持 `thread.Goto("phase")`；允许跨不同 `PhaseBlock` / 不同 `MissionFlow` 隔离，**不污染 `ProjectSymbolTable` 全局函数命名空间**；仍不做无限递归 `sub_phases`）。

#### M1.7.2 结构化变量/表达式槽与块级作用域类型表

> **防重复建模铁律**：绝不在 `src/graph/v3/` 里复制一套完整 `CodeExpr`；图内核只表达**面向积木表单的轻量结构化值槽**，复杂专家表达式继续走 `ParamValue::Expr`（单行逃生舱）或 `RawCode`。

- **涉及文件**：`src/graph/v3/{value,validation}.rs`、`src/code_gen/lower.rs`
- **具体改动**：
  1. **扩展 `ParamValue`（区分“点选变量”与“手写逃生舱”）**：
     - 新增 **`ParamValue::Var(String)`**：显式表示“引用当前作用域可见的已命名变量”（如 `subtitles`、`zone`、`timer`、`data`），不再与复杂表达式混进同一个 `Expr` 黑盒；
     - 新增轻量可嵌套 **`ParamValue::Op(Box<ParamExpr>)`**（仅覆盖积木 App 最常用的 4 类结构化槽位，且子操作数直接复用 `ParamValue`）：
       - `Unary { op, operand: ParamValue }`（`+`、`-`、`!`）
       - `Binary { op, left: ParamValue, right: ParamValue }`（覆盖全部 14 级常用二元运算：`+ - * / // % **`、`in`、`== != < <= > >=`、`&& || & ^ |`）
       - `Member { target: ParamValue, field: String }`（**仅用于 `List`/字典属性访问**，如 `position.stage`、`data[index].text`；**边界铁律**：任何对象方法调用如 `zone.Inside()`、`condition.Check()` 必须使用 `MethodCall` + `ParamValue::Ref`，严禁误用 `Member` 代替无参方法）
       - `Index { target: ParamValue, key: ParamValue }`（如 `data[index]`、`keys[i]`）
     - 保留 **`ParamValue::Expr(String)`** 专职作为“未覆盖原生表达式的专家逃生舱”（并在 M2 前端明确标识）；
     - **职责边界与全路径覆盖**：涉及 `_state.*` / 服装 / 成人玩具 / 手铐的查询仍优先推荐强语义 `NodeKind::StateQuery`；同时须确保 `SharedVarDecl.init`（`validate_standalone_param_value` / `lower_standalone_param_value`）、`collect_param_refs`、`collect_param_ref_nodes`、`param_contains_ref` 与 `detect_cycles(Data)` 全部同步递归遍历 `ParamValue::Op`（杜绝 Data 支配校验或 `bound_outputs` 漏绑定）。
  2. **块级作用域符号表与变量检查（`validation.rs`）**：
     - 为每个可编译块构建确定性作用域可见变量表：包含顶层共享句柄/全局、`MissionFlow.shared_vars`、`init_body` 中 `bind_local` 绑定与前驱流节点 `result_var`/`SetVar`/`LocalVar`/`For.var`、块参数提示 `params`（`FunctionBlock`/`PhaseBlock`/`ListenerBlock`）、以及官方完整内置变量（全局：`_state`、`_stagechanged`、`_timediff`、`_time`、`_save`、`_settings`、`_mod`、`_mods`、`_name`；局部：`_this`、`_args`、`_result`、`_eventdata`、`_eventname`，以及特定图库过滤回调 `data`）；
     - 对 `ParamValue::Var(name)` 校验合法标识符；为兼容 `.code` 常见的“先判空再懒初始化（`if timer == null: timer = 0`）”与跨文件 `Global(...)` 写法，**未在当前静态路径查到声明的 `ParamValue::Var` 仅发出 `Warning`（绝不作为阻断性 `Error`）**；在已知声明类型时执行基础端口类型兼容校验；
     - 对 `ParamValue::Op` 递归校验内部所有 `Ref` / `Var` / `Expr` 子节点与运算符合法性（含环路 `Ref` 检测）。
  3. **`ParamValue::Expr(String)` 轻量词法预检（`validation.rs`）**：
     - 在现有非空/单行检查基础上，新增单行词法扫描器（同时复用于 `SharedVarDecl.init` 的 `validate_standalone_param_value`）：
       - 仅识别双引号 `"..."` 字符串（`.code` 无单引号字符串），使用 `escaped: bool` 状态机精确处理 `\"` 与 `\\`（例如 `"C:\\"` 末尾偶数反斜杠后正确闭合引号），检查圆括号 `()`、方括号 `[]`、双引号 `"` 配平；
       - 字符串字面量之外的精准拦截规则：拦截任何 `#` 字符、拦截 `{` / `}` 花括号字面量、拦截 `.Destroy(` 禁语调用；拦截作独立主值或非下标位置的 `[...]` 裸列表字面量（仅允许紧密跟在标识符、`)`、`]` 后面的下标 `target[...]`）；对 `//` 区分合法整除（两侧均紧接有效操作数 Token，如 `a // b`、`(...) // 2`）与注释误用（位于行首、行尾、二元运算符/左括号/逗号之后，或右侧出现未经运算符隔开的多词说明文本）。

#### M1.7.3 编译器宏降级基础接口（`LoweringContext` + 续接切分）

> **目标**：把编译器从“封闭单块逐行翻译”升级为“支持跨标签裂变的模板降级引擎”，为 M3 预制游戏模板打好接口地基。

- **涉及文件**：`src/code_gen/lower.rs`、`src/graph/v3/{node,validation}.rs`
- **具体改动**：
  1. **引入 `LoweringContext`（编译期展开上下文）**：
     - 持有唯一符号计数器（`fresh_local_var(prefix)`、`fresh_label(prefix)`），保证生成的 `__cm2_*` 符号不与当前块、当前 `MissionFlow`、以及 `ProjectSymbolTable` 全局符号撞名；
     - 支持伴生代码注入：`hoisted_locals`（注入当前作用域 `Local(...)`）、`companion_listeners`（向当前作用域注入局部监听器标签体）、`companion_sublabels`（向当前作用域注入续接子标签）。
  2. **定义 `MacroExpander` 扩展接口与「续接流程切分（Continuation Splitting）」**：
     - 为 `NodeKind::Macro { macro_id }` 补齐签名注册与端口解析（如 `wait_seconds` 声明必填 `seconds: Number` 端口），在 `validation.rs` 中校验未知 `macro_id` 与必填参数；
     - 将 `lower_flow_chain` 重构为支持宏中断续接的管线：当遇到异步状态机类 `NodeKind::Macro`（如“等待 X 秒”后继续执行后续积木）时，宏展开器消费掉当前流链从 `out_flow` 开始的**剩余尾链**，将其打包为伴生续接子标签 `continuation_label`，并在当前标签创建局部监听器跳往该续接标签；
     - **显式防踩雷边界约束（必须在校验器与降级器中严格强制）**：
       1. **禁用范围（`validation.rs` 硬拦截）**：异步续接类宏仅允许出现在 **`PhaseBlock.body`（或无 `phases` 的 `MissionFlow.init_body`）的顶层/分支流中**；**严格禁止**出现在 `While` / `For` 循环体内部、模块级 `init`、独立 `FunctionBlock`、`PhaseBlock.local_functions` 以及全部 `ListenerBlock`（含 `listeners`、`flow.local_listeners`、`phase.local_listeners`）内部，且带有 `phases` 的 `MissionFlow.init_body` 也禁止使用（避免与首阶段自动 `Goto` 竞争）；同步宏不在此限；
       2. **多层 `If` 续接尾链栈 & 防同帧穿透**：降级器维护外围后继节点栈 `continuation_tails: Vec<String>`（记录每层外围 `If.out_next` 入口）。当 `If` 某分支发生异步续接切分时：① 使用独立副本的 `visited_flow` 降级 `[当前分支剩余节点] + [栈内全部外围 If.out_next 链]` 进续接子标签（**绝不污染外层兄弟分支的 `visited_flow`**，确保未挂起的 `else` 分支仍正常执行 `If.out_next`）；② 在发生异步切分的 `If` 分支末尾**显式发射 `CodeStmt::Return(None)`**，防止当前帧离开 `if` 块后立即穿透执行一次 `If.out_next`（避免与 2 秒后 `Goto` 重复执行两次）；
       3. **跨异步宏局部状态透传契约**：对于异步宏**之前**已在同阶段产生的活跃 `bound_outputs` 与局部 `result_var`（非外层 `shared_vars`）且被续接子标签引用的变量，降级器在发射 `thread.Goto(continuation_label, ...)` 时自动作为**命名参数透传**，避免因 `.code` `Goto` 销毁同级上下文而变 `null`。
  3. **最小探针宏闭环验证（只做 1 个探针，证明接口可用）**：
     - 注册 1 个探针宏 `macro_id = "wait_seconds"`（参数：`seconds: Number`），将其经 `LoweringContext` 自动降级为：唯一局部计时变量 `Local("__cm2_wait_t_1", 0)` + 显式绑定句柄 `Local("__cm2_wait_h_1", CreateListenerLocal("__cm2_wait_l_1"))` 累加 `_timediff` + 达标后先显式自毁 `__cm2_wait_h_1 = null` 再 `thread.Goto("__cm2_wait_next_1", ...)`（透传活跃前置变量）跳转到包含后续节点的续接子标签。

#### M1.7.4 重建高质量黄金标准与 M2 前置收口

- **涉及文件**：`tests/fixtures/v3_golden/`、`tests/v3_golden_snapshots.rs`、`docs/json_schema.md`、`src/error.rs`、`src/graph/v3/`、`src/code_gen/`
- **具体改动**：
  1. **重新生成高质量黄金标准（附量化验收红线）**：
     - 升级 3 组黄金夹具 JSON：
       - `MissionFlow` 面板/聊天/文本构造全部改用 `init_body` 中的图形化 `ApiCall` + `bind_local: true`（不再在 `shared_vars` 硬写构造函数字符串）；
       - `Snapshot 2` 的 `gallery_callback` 下沉至 `step3b`（或 `selectimage`）的 `PhaseBlock.local_functions`（不再污染全局函数表）；
       - 日常变量引用与运算/比较/属性访问全面使用 `ParamValue::Var` 与 `ParamValue::Op`（如 `duration >= maxduration`、`duration / maxduration`、`zone.Inside()` `MethodCall` + `Op` 逻辑组合、`data[index].text`）；
       - **量化验收红线**：3 组核心黄金夹具中**严禁再出现任何裸变量名、单次二元/一元运算或常规成员/下标访问的 `ParamValue::Expr`**，全套夹具残留的裸 `Expr` 仅限确实未覆盖的极少数专家复合语法（总计 ≤ 5 处）；同时新增 **第 4 组快照或子测试** 验证 `wait_seconds` 探针宏的续接切分输出（覆盖阶段主干续接、位于 `If` 分支内的 `return` 防穿透与跨等待前置变量透传）。
  2. **M2 前置收口**：
     - 更新 [docs/json_schema.md](json_schema.md) 为最终 **v3.0 权威 Schema + Tauri IPC 契约文档**（覆盖 `MissionModule`、`ParamValue` 全部变体、`Macro`、`local_functions`、`bind_local`）；
     - 为 `src/error.rs` 中的 `FlowError` 补全 `#[derive(Serialize, Deserialize, PartialEq, Eq)]`（当前所有变体已仅包含 `String`/`Vec<String>`），可直接作为 Tauri Command 返回错误；
     - 评估按职责拆分超大的 `src/graph/v3/validation.rs`（3,700+ 行）与 `src/code_gen/lower.rs`（2,500+ 行）为子模块目录，保持代码可维护性。
  3. **终审放行**：重新生成黄金快照后，派遣红队对 M1.6b + M1.7 实施成果及新黄金标准做最终复核，通过后正式关闭 M1、解锁 M2.0/M2。

---

## 4. 验收门槛

- **M1.6b 完成门槛**：6 项复现测试全部由红转绿，`cargo test` 与 `cargo clippy --lib` 0 warnings；
- **M1.7 完成门槛（代码与验证均已达标 ✅）**：
  - [x] `init_body` `bind_local`（含 `"thread"` 拦截）、`PhaseBlock.local_functions`、`ParamValue::Var`/`Op`、作用域变量检查（未声明仅 Warning）、`ParamValue::Expr` 词法拦截、`LoweringContext` + `wait_seconds` 探针宏（含 `If` 分支内 `return` 防穿透、跨等待局部引用透传、监听器句柄显式 `= null` 自毁与循环/监听器内拦截）均有完整单测覆盖；
  - [x] 升级后的黄金快照严格满足上述 `Expr` 量化红线（4 组核心+宏黄金夹具 `ParamValue::Expr` 均为 0），人工审阅干净可读；
  - [x] `FlowError: Serialize` 与 `docs/json_schema.md` v3.0 定稿完成；
  - [x] 红队审计 [`2026-12-05_m1_7_redteam_audit.md`](audit/2026-12-05_m1_7_redteam_audit.md) 全部 **4 P1 + 4 P2（P2-1~P2-4）** 已于 M1.7b 补丁关闭（`302 passed` / v3 Clippy 0 warnings），待快速复核放行 M2。
