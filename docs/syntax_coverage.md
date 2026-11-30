# .code 语法覆盖缺口审计报告

> 日期：2026-07-16（2026-11-30 依据官方 `docs/documentation.html` 语义复核修正）
> 方法：子代理对照官方文档（`docs/kb/documentation_part_002/003/004/006.md`，并以 `docs/documentation.html` 核实原意）与 `src/api/definitions.rs`、`src/code_gen/generator.rs`、`src/graph/types.rs` 逐项比对。
> 结论（2026-07-16 基线经 2026-11-30 复核修正）：原审计统计 168 个 NodeType（当前代码库已扩展至 188 个），覆盖约 139 个语法要素 + 官方对象方法（`List` 6 个、`Common.FunctionExists` 1 个、`Thread` 2 个、`Condition`/`ItemCondition`/`InteractArea.Check` 3 个，以及 `NPC` 26 / `MissionPanel` 10 / `MissionMenuItem` 16 / `Area` 6 / `Zone` 5 / `Text` 10 / `MessengerChat` 5 / `Audio` 2 / `Gallery` 3 / `Snapshot` 1 / `Input` 4 共 88 个对象方法）可通过 `CallMethod` 间接调用。2026-07-16 基线中真正"无法表达"的缺口除 **EventListener** 与 **StopAudio**（全局函数，非对象方法）外，还遗漏了 **`return [expr]` 提前退出**、**`Common.FunctionExists`** 与 **全局 `GetMods()`**；同时需明确 **`Foreach` 并非官方内置**（源自社区模组 `Lilith's Fun` 用户函数，官方遍历应使用 `for ... in ...`），`Wait`/`WaitForEvent`/`WaitForFinish` 亦非官方内置。更深层的代码生成器契约偏差见文末「2026-11-30 审计复核增补」。

---

## 概览统计

| 类别 | 官方要素数 | 已覆盖 | 仅 CallMethod | 缺失 | 复核备注 |
|------|-----------|--------|--------------|------|---------|
| 控制流 | 9 | 8 | 0 | 1 | 补录 `return [expr]` 提前退出（当前仅输出 `_result = ...`）；另 `Wait`/`WaitForEvent`/`Foreach` 非官方内置 |
| 全局函数 | 17 | 13 | 0 | 4 | 含全局 `GetMods()`（现有 `GetMods` 节点读取的是 `_mods` 全局变量而非 `GetMods()` 函数） |
| 游戏函数 | 45 | 44 | 0 | 1 | 含 `StopAudio` 全局函数（现版本已补齐节点） |
| 音频（全局 StopAudio） | 1 | 0 | 0 | 1 | `StopAudio` 为全局函数，现版本已补齐；`Audio` 对象另有 `Play`/`Length` 2 个方法 |
| 数学/向量/字符串/文件 | 40 | 40 | 0 | 0 | — |
| 对象构造函数 | 18 | 18 | 0 | 0 | — |
| 全局变量 | 9 | 7 | 0 | 2 | `_stagechanged` / `_name` 现版本已补齐节点 |
| List 方法 | 6 | 0 | 6 | 0 | `Insert` / `Remove` / `Count` / `Contains` / `IndexOf` / `Keys`（现已补齐专用节点） |
| 对象方法（NPC/MissionPanel/MissionMenuItem/Area/Zone/Text/MessengerChat/Audio/Gallery/Snapshot/Input/Common） | 89 | 0 | 89 | 0 | 修正：`NPC` 26、`Area` 6、`MessengerChat` 5、补录 `Common.FunctionExists` 1（原误计为 72） |
| EventListener | 2 | 0 | 0 | 2 | 注入 `_eventdata` / `_eventname`（现版本已补齐节点） |
| Thread.GetLabel | 1 | 0 | 0 | 1 | — |
| 语法结构（elseif、`+=`/`-=`/`*=`/`/=` 等） | 7 | 0 | 0 | 7 | 官方支持 `=`/`+=`/`-=`/`*=`/`/=`，不存在整除复合赋值运算符（`//` 仅作整除） |

---

## P0 — 无法绕行 / 生成质量受损

| 缺口 | 官方签名 / 来源 | 影响 | 建议 |
|------|----------------|------|------|
| **CreateEventListener / CreateEventListenerLocal** | `CreateEventListener(LabelName, EventName[, params...])`（`documentation.html:2836`） | 事件驱动监听器（`SetEvent` 触发、注入 `_eventdata` / `_eventname`）无法用每帧轮询的 Listener 替代 | 新增 EventListener 节点，`eventName` 参数 + `_eventdata` / `_eventname` 输出端口（现已新增） |
| **StopAudio** | `StopAudio(InstanceID[, FadeOutTime])`（kb part_003:1764） | 全局函数（非对象方法），`CallMethod` 无法表达 | 新增全局函数节点（现已新增） |
| **_stagechanged / _name 全局变量** | kb part_002:118 / :140 | 监听器中检测场景切换的常用手段，2026-07-16 基线无法表达 | 新增 `GetStageChanged` / `GetProjectName` 数据节点（现已新增） |
| **return [expr] 提前退出** | `return [expr]`（`documentation.html:563-575`） | `return` 可提前退出函数/标签并隐式设置 `_result`；仅写 `_result = expr` 无法提前退出后续语句 | 修复 `Return` 代码生成为 `return [{value}]` |
| **elseif 关键字** | kb part_002:230（`documentation.html:525`） | 多路分支生成嵌套 if，合法但可读性差 | 生成器优化：False 分支首节点为 If 时折叠为 elseif（见 P3-5） |
| **复合赋值 `+=` / `-=` / `*=` / `/=`** | kb part_002:166（`documentation.html:468`） | 只能用 `i = i + 1` 模拟（注意：官方支持 `=`/`+=`/`-=`/`*=`/`/=`，**不存在**整除复合赋值，`//` 仅作整除运算符） | `SetVariable` 增加 `op` 参数（`=`/`+=`/`-=`/`*=`/`/=`） |
| **TriggerSexOrgasm** | kb part_003:1687 | 需组合 `SetEcstasy(1)`+`SetAction` 模拟，非原子语义 | 新增简单节点（现已新增） |

## P1 — 常用 API 缺专用节点（目前靠 CallMethod / CallFunction 手输）

| 缺口 | 说明 | 建议优先级 |
|------|------|-----------|
| **Translate(Key[, params...])** | 本地化核心函数，UI 文本高频使用 | 高 |
| **Warning / Error** | 日志三级别只做了 Log | 高（给 Log 加 level 枚举参数即可） |
| **FunctionExists** | 跨 mod 防御性调用（全局函数） | 中 |
| **Common.FunctionExists(FunctionName)** | 所有对象通用的引擎/扩展方法存在性检查（`documentation.html:2648`） | 中 |
| **GetMods()** | 返回已安装 BepInEx Mod 的 GUID 列表（`documentation.html:623`；注意区别于读取 `_mods` 全局变量的节点） | 中 |
| **GetModVersion([ModGUID])** | mod 依赖检查 | 中 |
| **Thread.GetLabel()** | 状态机自检当前位置 | 中 |
| **List 方法 ×6** | `Insert` / `Remove` / `Count` / `Contains` / `IndexOf` / `Keys`，List 是核心集合类型 | 高 |
| **NPC 方法 ×26** | `Warp` / `AddWaypoint` / `IsAlive` / `SeesPlayer` / `SeesFlashing` 等高频方法全得手输（原误计为 22，官方实际 26 个） | 高（先做 5 个高频） |

## P2 — 冷门 API，CallMethod 可接受

MissionPanel（10）、MissionMenuItem（16）、Area（6：`SetVisible`/`SetColor`/`SetOutline`/`SetCompass`/`Inside`/`Distance`）、Zone（5）、Text（10）、MessengerChat（5：`Add`/`Clear`/`SetButtons`/`Clicked`/`Opened`）、Gallery（3）、Snapshot.Save（1）、Audio.Play/Length（2）、Input（4）、InteractArea.Check（1，动态返回类型难以静态表达）、Common.FunctionExists（1）。

---

## P3 — "加轮子"结构性优化点

### P3-1 对象方法生态全靠 CallMethod 兜底（架构取舍）

50+ 个对象方法需用户记忆大小写敏感的方法名与参数顺序，是出错主要来源。**轮子建议**：做"对象方法选择器"——选中 CallMethod 节点后按对象类型弹出方法下拉+参数模板，而不是逐个加节点。

### P3-2 `_state` 嵌套属性探针

GetStateBool/Number 只暴露扁平硬编码键。`_state.Position.x`、`_state.Camera.pitch`、`_state.Handcuffs.Type`、`_state.Exposed.All`、`_state.Cosplay.<name>`、`_state.NPCs[n].*` 等嵌套路径只能靠 Variable 手写字符串。**轮子建议**：`_state` 路径浏览节点（树形选择器，类似命名空间选择器），输出类型安全。

### P3-3 CreateArea 缺 cuboid 参数集

官方支持 sphere/cylinder/cuboid 三种，当前只有 x/y/z/r/h。cuboid 需 x1,y1,z1,x2,y2,z2,w,h。

### P3-4 For 循环体验

For+Range 需要手动连线。**轮子建议**：For 节点直接提供 start/stop/step 参数，无 iterable 连线时自动包装 `Range()`。

### P3-5 elseif 折叠

False 分支首节点是 If 且无其他入度时生成 `elseif` 而非嵌套。非功能性优化，提升生成代码可读性。

### P3-6 用户定义函数语义

当前"函数"= 某线程里的普通 Label + CallFunction 引用。**轮子建议**：LabelContainer 加"函数"标记（参数列表元数据），属性面板可视化定义参数，调用处 CallFunction 参数自动带名。

### P3-7 条件 DSL 已部分解决

CreateCondition 组合编辑器已落地（6.5 节）。后续可加：表达式实时校验（括号配平、token 合法性）、常用条件模板收藏。

### P3-8 GetKeys/GetValues 存疑

`code_api_reference.md` 提到的 `GetValues()` 在官方 Objects 文档中不存在，可能非官方 API，暂不实现。

---

## 优先级路线图（建议）

1. **P0 修复**（小工作量、解除"无法表达"）：EventListener 节点、StopAudio、_stagechanged/_name、TriggerSexOrgasm
2. **P1 高频节点**：Log level 枚举、Translate、List 六方法、NPC 五高频方法
3. **生成器优化**：elseif 折叠、SetVariable 复合赋值、For 自动包装 Range
4. **体验轮子**：_state 探针选择器、CallMethod 对象方法下拉、CreateArea cuboid

---

## 2026-11-30 审计复核增补

> 说明：以下为 2026-11-30 将官方原始文档 `docs/documentation.html` 与当前代码库（`src/code_gen/generator.rs`、`src/api/method_registry.rs`、`src/api/definitions.rs`）逐项复核后发现的底层语法/契约偏差。当前尚未修改 `src/` 源码，记录于此作为代码生成器 P0 修复输入：

1. **位置参数 vs 命名参数契约错配**：官方约 80+ 个函数在 `.code` 中要求位置参数（如 `CreateThread("m1")`、`CreateListener("l")`、`Global("k", v)`、`Range(0, 10)` 等），而当前 `generate_node_call` 通用分支对所有参数统一强行输出 `key=value` 命名参数，导致大量生成脚本在游戏加载器中参数绑定错误或直接失败。
2. **非法字面量与 Vector 分量索引**：`.code` 语言没有 `[...]` 数组字面量与 `{...}` 字典字面量（必须通过 `CreateList(...)`、`Vector(...)`、`Quaternion(...)`、`Color(...)` 构造），且 `Vector` / `Position` 的分量键为 `.x` / `.y` / `.z` 而非 `[0]` / `[1]` / `[2]`。
3. **捏造 API 与方法注册表错误**：
   - 流程节点中 `Wait`、`WaitForEvent`、`WaitForThread`（`.WaitForFinish()`）以及 `ForeachNode`（`Foreach(...)`，源自社区模组 `Lilith's Fun` 用户函数）均**不是**官方 `.code` 内置语法或内置函数；
   - `src/api/method_registry.rs` 中存在 25+ 个与官方不符的错误方法定义（包括为 9 个官方对象虚构了 `.Destroy()` 方法；官方对象通过将所有引用置 `null` 释放引用计数自动销毁）。
4. **表达式与控制流语义偏差**：
   - `CheckCosplay` 当前生成裸标识符 `Cosplay_xxx`（仅属于 `CreateCondition("...")` 条件字符串 DSL），在 `.code` 表达式中应生成 `_state.Cosplay["<id>"] == true`；
   - `CheckEquipment` 当前生成 `_state.AdultToys.X != null`（官方语义仅表示“拥有”），判断是否装备应为 `_state.AdultToys.X == true`（手铐佩戴状态查 `_state.Handcuffs.State`）；
   - `Return` 当前仅输出 `_result = {value}` 而未生成 `return [{value}]`，无法提前退出当前标签/函数；
   - `CheckCondition`、`GetPosition.out_stage`、`Goto` 等节点存在参数名错配与引号剥离/保留错误。
5. **`docs/kb/*.md` 文档转换瑕疵**：从 `docs/documentation.html` 拆分转换 `docs/kb/*.md` 时存在两类格式损坏——`<span class="comment">` 失去 `#` 注释语义、以及 `<i>_eventdata</i>` / `<i>_eventname</i>` 等带前导下划线的变量名被 Markdown 误转为斜体损坏标记（多出尾部下划线）。所有 `.code` 语法核验均已直接以 `docs/documentation.html` 为准。
