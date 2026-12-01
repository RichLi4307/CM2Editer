# Custom Missions 2 `.code` DSL 权威参考

> **唯一权威依据**：`docs/documentation.html`（官方英文 API 文档，Crisp2002）及 `docs/examples/`（不含合成测试夹具 `simple_mission/`）中的真实 `.code` 模组脚本。
> 中文版 `docs/documentation_zh.html` 为社区翻译，存在部分章节缺失与个别错译，一切语义以英文原版为准。

---

## 1. 程序结构与词法基础

### 1.1 文件结构与合并规则

- 每个 Mod 项目位于游戏根目录 `CustomMissions2/<项目名>/` 下。
- 一个项目可拆分为多个 `.code` 文件，文件编码必须使用 **UTF-8**（确保多语言字符串正确导入）。
- 加载时，所有 `.code` 文件会合并为单一脚本；官方文档注明**可能按字母顺序合并，但不应依赖合并顺序**，应确保代码在任意合并顺序下都能正常工作。
- `meta.json` 对游戏加载器是**可选**文件，用于配置多语言标题、描述与智能手机设置菜单（其值通过全局变量 `_settings` 读取）。

### 1.2 顶层执行与标签入口

- **没有强制的 `main:` 入口标签**：`main:` 只是社区常用的命名约定，而非语言语法要求。
- 顶层语句在脚本加载时**直接按顺序执行**，且**顶层语句可以与顶层标签（Label）定义混排**。

```code
# 顶层语句直接按顺序执行，可与标签定义混排
thread = CreateThread("init")

init:
	Log("Mission initialized")
```

### 1.3 缩进、代码块与注释

- **缩进必须使用 Tab（`\t`）**，由 Tab 缩进层级决定代码块归属（不可用花括号）。
- **只有标签（Label）定义后加冒号 `:`**；`if` / `elseif` / `else` / `while` / `for` 语句后**绝对不加冒号**。
- **没有 `{ ... }` 或 `[ ... ]` 代码块语法**；允许空分支与空标签。
- **注释符号仅为 `#`**（仅支持单行注释）。
- **严禁将 `//` 当作注释**：在 `.code` 中，`//` 是**整数除法（向下取整）运算符**！

### 1.4 嵌套标签与尾随逗号

- 标签可以嵌套定义：内部标签既可用作局部辅助函数、线程/监听器入口，也可作为线程对象的自定义方法（通过 `thread.SubLabel(...)` 调用）。
- 函数与方法调用的参数列表末尾**允许尾随逗号**（例如 `Color(0.5, 1, 1,)`）。

### 1.5 数据类型、内置常量与求值细节

- **5 种基本类型**：`Number`、`String`、`Boolean`、`List`、`Object`。
- **3 个内置常量**：`true`、`false`、`null`（不存在其他空值字面量）。
- **无列表/字典字面量语法**：`.code` 中不存在 `[...]` 或 `{...}` 字面量，构造集合或复合数据必须调用 `CreateList(...)`、`Vector(...)`、`Quaternion(...)`、`Color(...)` 或 `Range(...)`。
- **未定义标识符求值**：读取未定义的变量名时，运行时会**静默求值为 `null`**（但对 `null` 执行索引访问或方法调用会引发运行时错误）。
- **一元负号防御惯例**：多份社区真实脚本在表达式或参数中书写负数字面量时，习惯用括号包裹（如 `(-1)`、`(-180)`），建议遵循以避免部分表达式上下文中的解析歧义。

---

## 2. 标签、作用域、函数与参数传递

### 2.1 位置参数与命名参数完全分离

`.code` 的参数传递机制将**位置参数**与**命名参数**完全隔离：

- **位置参数（无名参数）**：按顺序放入目标作用域的内置 `List` 变量 **`_args`**（0 基索引：`_args[0]`、`_args[1]`...）。
- **命名参数（`key = value`）**：直接绑定为目标作用域中的同名局部变量，且**不会进入 `_args`**。

```code
variable1 = function_add(2, 3)
Log(variable1) # 输出: 5
variable2 = function_mult(a=2, b=3)
Log(variable2) # 输出: 6

function_add:
	_result = _args[0] + _args[1]

function_mult:
	return a * b
```

> **⚠️ 参数写法铁律**：凡官方文档签名中**不带 `name = `** 的参数，调用时必须按**位置参数**传入（例如 `Log("hi")`、`CreateThread("m1")`、`CreateListener("l")`、`CreateCondition("Exposed_All")`、`AddCurrentRP(10)`、`CreateGallery(cb, cond, area)`、`StopAudio(id)`），**严禁**自行捏造 `labelName=`、`output=`、`condition=`、`value=` 等参数名！
>
> 若自定义标签希望同时兼容位置与命名传参（社区常见写法），可在标签开头检查 `if x == null` 后回退读取 `_args[0]`。

### 2.2 作用域链“默认向上透写”规则

- 函数调用与线程会创建自己的局部作用域，并可读取更高层（父作用域/全局）的变量。
- **核心陷阱（默认向上透写）**：在子作用域内执行普通赋值 `x = v` 时，如果外层（父作用域或全局）**已存在**同名变量 `x`，`.code` 会**直接修改外层变量**，不会自动新建局部变量！
- **遮蔽外层同名变量**的唯二手段：
  1. 通过**命名参数**传入（如 `fn(name="local")` 会隐藏外层同名 `name`）；
  2. 显式调用 **`Local("name"[, value])`** 在当前作用域强制创建局部变量。
- **操作全局变量**：在函数/标签内部创建新的全局变量，或穿透同名局部变量访问/修改全局变量，必须使用 **`Global("name"[, value])`**。
- 使用同一标签创建的多个线程各自拥有独立的局部变量实例，但共享它们父作用域中的变量。

### 2.3 内置局部变量

| 变量 | 适用范围 | 说明 |
|------|----------|------|
| `_this` | 所有作用域 | 对**当前线程**的引用（不仅限于主线程） |
| `_args` | 函数 / 标签 / 线程调用 | 传入的**位置参数**列表（0 基 `List`）；命名参数不在此列表中 |
| `_result` | 函数 / 标签 | 函数返回值；若未设置，默认返回 `null` |
| `_eventdata` | `EventListener` 回调内 | 单次 `SetEvent` 传入的数据 |
| `_eventname` | `EventListener` 回调内 | 触发当前回调的事件名（便于同一标签处理多个事件） |
| `data` | `CreateGallery` 过滤回调内 | 当前待筛选照片的元数据 |

> **澄清**：`duration` 与 `time` **不是**内置局部变量（官方计时示例中的计时变量属于用户自定义的普通变量）。

### 2.4 `return` 与动态调用

- **`return [expr]`**：使用 `return` 可提前退出当前函数/标签；若 `return` 后紧跟表达式，会隐式将 `_result` 设为该表达式的值。
- **`CallFunction` / `CallMethod`**：
  - `CallFunction(FunctionName[, Parameters])` 或 `CallFunction(FunctionReference)`：通过函数名字符串或参数描述列表动态调用函数/标签。
  - `CallMethod(Thread, MethodName[, Parameters])` 或 `CallMethod(MethodReference)`：动态调用线程对象上的方法（或嵌套标签）。
- **`FunctionExists(FunctionName)` 与 `obj.FunctionExists(FunctionName)`**：仅对引擎内置函数或 C# BepInEx 扩展函数有效，**不适用于 `.code` 脚本中通过标签定义的函数**。

---

## 3. 并发原语与生命周期

> **核心声明**：官方 `.code` 引擎是帧回调驱动模型，**没有任何同步阻塞或协程挂起原语**——不存在 `Wait()`、`WaitForEvent()`，线程对象也没有任何阻塞等待结束的方法，所有对象也没有 `.Destroy()` 方法。

### 3.1 引用计数（RAII）销毁

所有 `Object`（包括 `Thread`、`Listener`、`Area`、`Zone`、`MissionPanel`、`NPC`、`Audio` 等）均通过**引用计数**管理生命周期。当引用计数归零时（例如将变量赋值为 `null`，或持有引用的上下文被销毁），对象会自动销毁。

### 3.2 `Thread`（`CreateThread` / `Goto` / `GetLabel`）

- `CreateThread(labelName[, Named_Or_Unnamed_Parameter]...)`：创建线程对象并**立即执行一次**入口标签。
- `thread.Goto(labelName[, Named_Or_Unnamed_Parameter]...)`：将线程切换到目标标签，目标标签代码将在**下一帧**执行一次。
  - 切换标签时，旧的同级上下文会被销毁，旧上下文持有的 `Object` 引用也会被移除。
  - **注意控制流**：`Goto` 只是安排下一帧跳转，**不会像 `return` 那样立刻中断当前代码块中后续语句的执行**；若不希望同一帧继续执行 `Goto` 后方的语句，应放在分支末尾或配合 `return`。
- `thread.GetLabel()`：返回当前线程所在标签名（`String`）。
- 线程内部嵌套定义的标签可作为方法通过 `thread.SubLabel(...)` 调用。

### 3.3 `Listener`（`CreateListener` / `CreateListenerLocal`）

- **每帧执行**：`CreateListener` 与 `CreateListenerLocal` 注册的标签会在**每一帧**运行一次（绝非每秒），且其局部作用域中的变量会**跨帧保留**。
- **作用域与销毁差异**：
  - `CreateListener(labelName[, ...])`：在**标签定义所在的作用域**（词法作用域）中创建监听器，按引用计数存活。
  - `CreateListenerLocal(labelName[, ...])`：在**调用 `CreateListenerLocal` 所在的作用域**中创建监听器，可直接访问调用方局部变量而无需显式传参；但**当父作用域销毁时，监听器也会被强制销毁——即使外部仍持有该监听器的引用**。
- **官方计时写法**（通过 `_timediff` 累加自定义变量）：

```code
thread = CreateThread("m1")

m1:
	Log("start timer")
	listener = CreateListener("l", waittime = 5)
	l:
		if timer == null
			timer = 0
		timer = timer + _timediff
		if timer >= waittime
			thread.Goto("m2")
m2:
	Log("5 seconds have passed")
```

### 3.4 `EventListener`（`CreateEventListener` / `CreateEventListenerLocal`）vs `GetEvent`

| 机制 | 触发时机 | 执行方式 | 数据载体与限制 |
|------|----------|----------|----------------|
| `CreateEventListener(LabelName, EventName[, ...])` / `CreateEventListenerLocal(...)` | 调用 `SetEvent(EventName[, Value])` 时 | **立即同步执行**（可能插入其他脚本执行中途，其他状态未必是最新） | 回调内自动注入 `_eventdata` 与 `_eventname`；`Local` 版随父作用域销毁 |
| `GetEvent(EventName)` | **下一帧轮询**（`SetEvent` 仅在下一帧有效） | 在普通 `Listener` 中轮询 | 返回包含传入数据的数字索引 `List`（无数据时可能含 `null`）或 `null`；`SetEvent` 不能传递除 `List` 外的 `Object` |

---

## 4. 操作符与控制流

### 4.1 操作符完整表（14 级）

| 类别 | 符号 | 说明 |
|------|------|------|
| 幂运算 | `**` | 乘方 |
| 逻辑非 | `!` | 布尔取反 |
| 一元正负 | `+`, `-` | 一元正号、一元负号（负数建议加括号如 `(-1)`） |
| 乘/除/整除/取模 | `*`, `/`, `//`, `%` | **`//` 为整数除法（向下取整）**，绝非注释 |
| 加减（含字符串拼接） | `+`, `-` | `"prefix_" + key` |
| 成员检查 | `in` | 检查元素是否属于列表 |
| 大小比较 | `<`, `<=`, `>`, `>=` | 数值比较 |
| 相等比较 | `==`, `!=` | 相等、不等 |
| 非短路逻辑与（AND） | `&` | **布尔逻辑与（非按位运算）**，总是求值两侧表达式 |
| 逻辑异或（XOR） | `^` | **布尔逻辑异或（非按位运算）** |
| 非短路逻辑或（OR） | `\|` | **布尔逻辑或（非按位运算）**，总是求值两侧表达式 |
| 短路逻辑与 | `&&` | 左侧为 `false` 时不求值右侧 |
| 短路逻辑或 | `\|\|` | 左侧为 `true` 时不求值右侧 |
| 赋值与复合赋值 | `=`, `+=`, `-=`, `*=`, `/=` | 无 `//=` |

#### `&` vs `&&` 短路差异（官方 Tips）

```code
if (list != null) & (list[0] == 1)     # 崩溃！& 会对两侧都求值，list 为 null 时 list[0] 报错
	Log("Test")
if (list != null) && (list[0] == 1)    # 正确：&& 短路，list 为 null 时不求值右侧
	Log("Test")
if list != null                        # 最推荐：无外层括号 + 嵌套 if（需注意添加 else/elseif 时较繁琐）
	if list[0] == 1
		Log("Test")
```

### 4.2 控制流

- **`if` / `elseif` / `else`**：关键字 `elseif` 连写无空格；条件后不加冒号。

```code
if x == 0
	Log("zero")
elseif x < 0
	Log("less than zero")
else
	Log("greater than zero")
```

- **`while`**：支持 `break` 提前退出循环。

```code
i = 10
while i >= 0
	if i == 3
		break
	Log(i)
	i = i - 1
```

- **`for x in list`**：遍历列表中的值（可配合 `Range(stop)` 或 `Range(start, stop[, step])` 生成临时整数列表，注意 `stop` 不被包含）；支持 `break`。

```code
for i in Range(5, 10)
	Log(i)
```

- **控制流缺失澄清**：官方 `.code` **没有 `continue` 关键字**，也**没有内置 `Foreach` 函数**。

### 4.3 官方性能 Tips

```code
# 更快（无外层括号）vs 更慢
if value == 0
	...
if (value == 0)
	...

# 更快（字符串索引直接命中）vs 更慢（数字索引需先转字符串）
list["0"] = "test"
list[0] = "test"

# 更快（点号属性访问）vs 更慢（下标访问）
list.arg1 = "test"
list["arg1"] = "test"
```

---

## 5. 内置全局变量与 `_state`

### 5.1 9 个内置全局变量

| 变量 | 类型 | 说明 |
|------|------|------|
| `_state` | `List` | 只读玩家状态快照（每帧前更新，不要直接修改，应调用游戏函数） |
| `_stagechanged` | `Boolean` | 本帧与上一帧之间场景是否切换 |
| `_timediff` | `Number` | 上一帧到本帧的游戏内时间差（已计入减速与暂停） |
| `_time` | `Number` | 累计游戏内时间（已计入减速与暂停） |
| `_save` | `List` | 随存档持久化的列表（不能存放除 `List` 外的 `Object`） |
| `_settings` | `List` | `meta.json` 设置菜单中当前的设置值 |
| `_mod` | `List` | 共享给其他项目的列表（非 `List` 的 `Object` 会被移除） |
| `_mods` | `List` | 所有激活项目列表：数字索引为项目文件夹名字符串，项目名索引为该项目的 `_mod` 列表 |
| `_name` | `String` | 当前项目自身名称（与 `_mods` 中使用的名称一致） |

### 5.2 `_state` 完整结构树

```text
_state (List)
├── DateTime              (日期时间，非白天布尔值；白天判定请用 _state.DayTime)
├── DayTime               Boolean (是否白天)
├── NPCArea               Boolean (是否处于 NPC 出现区域)
├── FirstPerson           Boolean (是否第一人称视角)
├── Bodypaint             Number  (人体彩绘状态数值，0 = 无)
├── Blindfolded           Boolean
├── Peeing                Boolean
├── Moving                Boolean
├── Dashing               Boolean
├── Crouching             Boolean
├── Sitting               Boolean
├── InLight               Boolean
├── Orgasm                Boolean
├── Bukkake               Boolean
├── NearNPC               Boolean
├── ShowingOff            Boolean
├── Watched               Boolean
├── Futanari              Boolean
├── Invisible             Boolean
├── InOpenToilet          Boolean
├── GameOver              Boolean
├── Action                String
├── Ecstasy               Number
├── Detection             Number
├── Rank                  Number
├── Vibrator              String  (Off / Low / High / Random)
├── Piston                String  (Off / Low / Medium / High / Random)
├── RpBonus               Number
├── HeartRate             Number
├── Stamina               Number
├── StaminaMax            Number
├── Moisture              Number
├── FoundNPC              Number  (发现玩家的 NPC ID，-1 = 未触发)
├── Handcuffs
│   ├── State             Boolean
│   └── Type              String  ("None" / "Handcuff" / "KeyHandcuff" / "TimerHandcuff")
├── Exposed
│   ├── None              Boolean
│   ├── Front             Boolean
│   ├── Upper             Boolean
│   ├── HipCrouch         Boolean
│   ├── Hip               Boolean
│   └── All               Boolean
├── Position
│   ├── stage             String
│   ├── laststage         String
│   ├── x, y, z           Number
│   └── rx, ry, rz, rw    Number  (四元数)
├── Camera
│   ├── stage             String
│   ├── x, y, z           Number
│   ├── rx, ry, rz, rw    Number
│   ├── pitch             Number
│   └── yaw               Number
├── CameraTarget
│   ├── Face              {x, y, z}
│   ├── Body              {x, y, z}
│   └── Crotch            {x, y, z}
├── Cosplay
│   ├── [cosplayName]     Boolean (键存在 = 玩家拥有；true = 当前穿着，false = 未穿着)
│   └── [0], [1], ...     String  (0 基数字索引，值为当前穿着的服装名)
├── Skills
│   └── [skillName]       Boolean (仅限可在电脑上切换激活的技能)
├── DroppedItems [0..n]
│   ├── Type              String
│   └── Position          {stage, x, y, z, rx, ry, rz, rw}
├── AdultToys
│   └── [toyName]         Boolean (键存在 = 玩家拥有；true = 已装备，false = 未装备；键不存在 = 未拥有)
├── Items
│   └── [itemName]        Number  (物品数量)
├── Missions
│   ├── Completed         Number  (已通关的不同任务数)
│   ├── Count             Number  (任务总数)
│   ├── [MissionID]       Number  (通关次数)
│   └── [stage].Completed, [stage].Count
├── CurrMissions
│   ├── Completed, Count
│   ├── [MissionID]       Number  (当前进度 0..1)
│   └── [stage].Completed, [stage].Count
├── Coat
│   ├── Dropped           Boolean
│   ├── Front             String  (Closed / Open1 / Open2 / None)
│   └── Back              String  (Closed / Open / None)
└── NPCs [0..n]
    ├── ID                Number
    ├── Position          {stage, x, y, z, rx, ry, rz, rw}
    ├── SeesPlayer        Boolean
    ├── SeesFlashing      Boolean
    ├── Headset           Boolean
    ├── Glasses           Boolean
    ├── Smartphone        Boolean
    ├── AvatarType        String
    ├── FixedType         String
    ├── Sitting           Boolean
    └── State             String
```

### 5.3 `CreateCondition` 模板字符串 vs `.code` 原生表达式

`CreateCondition(Condition[, id = ID])` 使用专用微型 DSL 字符串（`[...]` 表示 AND、`(...)` 表示 OR、`!` 表示 NOT；详细关键词见 `docs/kb/documentation_part_006.md` Mod Constants 节及 [归档设计参考](archive/if_condition_design_20261201_v2archive.md)）：

```code
cond = CreateCondition("[Exposed_Front, !Crouching, IsDayTime]")
if cond.Check()
	Log("Condition met")
```

> **⚠️ 严禁混淆两套语法**：`Cosplay_xxx`、`OwnsCosplay_xxx`、`IsDayTime`、`FPCamera`、`AdultToy_xxx`、`Exposed_xxx` 等条件关键词**仅能用于 `CreateCondition("...")` 的字符串参数内部**，绝对不可直接写入 `.code` 的 `if` 表达式！在原生 `if` 表达式中，应直接访问 `_state.DayTime`、`_state.FirstPerson`、`_state.Cosplay["..."] == true`、`_state.AdultToys.Vibrator == true` 或调用 `cond.Check()`。

---

## 6. 数据结构 API（官方内置 vs 社区惯用法）

### 6.1 官方 `List` 构造与全部 6 个方法

`List` 是 `.code` 唯一的内置集合类型，同时承担数组与字典角色；**所有键在内部均会转换为 `String` 存储**。

```code
# 构造、复制与 JSON 加载
a = CreateList()                                 # 空列表
b = CreateList("a", "b", "c")                    # 0 基位置元素: "0"->"a", "1"->"b", "2"->"c"
c = CreateList(x=1, y=2, "tag")                  # 混合具名与位置参数
d = Copy(c, true)                                # 第二个参数为可选 deepCopy
e = CreateListFromJson(file = "data.json")       # 从 JSON 文件加载
```

| 方法签名 | 返回值 | 官方语义与注意事项 |
|----------|--------|--------------------|
| `Insert([index = InsertAt][, Value1][, Value2]...)` | `null` | 在指定数字索引插入（未指定 `index` 时追加到连续数字末尾） |
| `Remove([index = RemoveFrom][, count = Count])` | `null` | **仅按数字索引移除**，并将后续数字索引项前移；未指定 `index` 从末尾移除，默认 `count = 1`。**删除字符串键必须直接赋值 `list[key] = null`（或 `list.key = null`），不可用 `Remove(key)`** |
| `Count()` | `Number` | **仅统计从 `0` 开始的连续数字索引数量**，遇到空洞（`null`）立即停止并返回该空洞索引；不统计字符串键 |
| `Contains(Value)` | `Boolean` | 检查列表是否包含指定值 |
| `IndexOf(Value)` | `String` / `null` | 返回首次出现该值的键（**始终为 `String`**，即使曾用数字作索引）或 `null` |
| `Keys([IncludeAll])` | `List` | 返回包含键名的新 0 基 `List`；默认**不包含**连续数字索引，传入 `true` 才包含 |

### 6.2 常见官方数学与辅助构造方法

- **复合结构列表构造**：`Vector(x, y[, z])`、`Quaternion(rx, ry, rz, rw)`、`Color(r, g, b[, a])`、`Range([start,] stop[, step])`
- **常用数学函数**：`Random([[minInclusive], maxExclusive])`、`RandomInt([[minInclusive], maxExclusive])`、`Sin`、`Cos`、`Tan`、`Asin`、`Acos`、`Atan`、`Floor`、`Ceil`、`Sign`、`Abs`、`Trunc`、`Round`、`LogN`、`Log2`、`Log10`、`Min`、`Max`

### 6.3 常见社区惯用法（非官方内置）

> **⚠️ 非内置声明**：官方 `.code` 引擎**并未内置** `StaticDict`、`DynamicDict`、`RecordSet`、`Queue`、`Stack`、`Foreach`、`GetKeys`、`GetValues`、`Clear`、`Enqueue`、`Dequeue` 或 `GetCount`！

部分大型社区模组（例如 `docs/examples/Lilith's Fun/` 中的 `_enhancedDict.code`、`_stackAndQueue.code`、`utilFuctions.code`）利用**嵌套标签 + `CreateThread`** 模拟面向对象（OOP）类与工具函数，例如：

```code
# 社区模组自定义实现模式示例（需自备对应标签定义，非官方内置！）
dict = CreateThread("DynamicDict")
dict.Insert("hp", 100)
```

- 这类容器或 `Foreach(list, behaviour)` 属于**模组作者自行编写的 `.code` 代码库**；
- 独立新建的模组如果未引入相应的 `.code` 定义文件，**绝对不能直接调用**上述名字。

---

## 7. 代码生成现状对照（诚实审计）

以下对照基于对 `src/code_gen/generator.rs` 的只读核查，如实区分已对齐项与**待修复偏差**：

| 特性 / 节点 | 当前 `generator.rs` 实现 | 官方 `.code` 真实语义 | 状态 |
|-------------|--------------------------|-----------------------|------|
| `If` / `While` / `For` / `Break` | 小写关键字 + Tab 缩进；`For` 支持自动回退 `Range(start, stop[, step])` | 小写关键字 + Tab 缩进；`If`/`While` 无外层括号更快 | ⚠️ 部分对齐（条件仍强制包括号） |
| `CreateCondition` / `CreateArea` | `CreateCondition` 首参位置传入；`CreateArea` 按形状展开参数 | 首参位置传入 + 可选 `id=`；按形状区分参数 | ✅ 已对齐 |
| `CreateThread` / `*Listener` / `StopAudio` / `Log` / `CallMethod` | 位置参数 + 展开 `params` 或对应函数映射 | 符合官方构造/调用签名 | ✅ 已对齐 |
| Data 变量命名与表达式内联 | `var_{id}_{port}` + `evaluate_data_output` 递归内联 | 局部变量引用或内联表达式 | ✅ 已对齐 |
| **B 类普通函数调用** | `generate_node_call` 将所有参数一律生成 `paramName=value`（如 `AddCurrentRP(value=10)`、`Format(fmt=..., params=...)`、`SetAction(action=...)`、`CreateList(keyValues={...})`） | 签名不带 `name = ` 的参数必须按**位置参数**传入 | ⚠️ **待修复偏差** |
| **列表 / 向量字面量** | `format_literal`、`MakeVector`、`GetPosition`、`For` 回退输出 `[x, y, z]`、`[]` 或 `{k=v}` | `.code` 无 `[...]` / `{...}` 字面量，必须用 `Vector(...)` / `CreateList(...)` | ⚠️ **待修复偏差** |
| **`Return` 节点** | 生成 `_result = {value}` | `return` / `return {value}`（需立即退出函数） | ⚠️ **待修复偏差** |
| **非官方阻塞 / 遍历节点** | 仍为 `Wait`、`WaitForEvent`、`WaitForThread`、`ForeachNode` 生成游戏引擎不存在的调用 | 官方无阻塞等待原语与内置 `Foreach`，应改用 `Listener` + `Goto` 或移除 | ⚠️ **待修复偏差** |
| **`CheckEquipment` 节点** | 生成 `_state.AdultToys.{t} != null` | 仅检测是否拥有；检测“是否已装备”应为 `_state.AdultToys.{t} == true` | ⚠️ **待修复偏差** |
| **`CheckCosplay` 节点** | 输出裸 `Cosplay_{k}` 或 `(Cosplay_a && Cosplay_b)` | 裸 `Cosplay_xxx` 非合法 `.code` 表达式，应为 `_state.Cosplay["{k}"] == true` 或 `CreateCondition("Cosplay_{k}").Check()` | ⚠️ **待修复偏差** |
| **`ListenerContainer` 标签体与嵌套作用域** | `generate_thread` 生成顶层 `CreateListener` 调用但**未生成 `thread.listeners` 的标签体**；所有标签顶层扁平生成并强制插入 `thread = _this` | 必须生成对应监听器标签体，且支持嵌套标签词法作用域 | ⚠️ **待修复偏差** |

---

## 8. 中英文档差异（核实版）

经逐条核对英文官方原版 `docs/documentation.html` 与社区中文翻译 `docs/documentation_zh.html`：

### 8.1 关键错译

- **逻辑运算符误译为按位运算**：`docs/documentation_zh.html`（第 424–426 行）将 `&`、`^`、`|` 错译为“按位与 (AND)”、“按位异或 (XOR)”、“按位或 (OR)”；实际上它们是**非短路布尔逻辑运算**（与短路 `&&`、`||` 相对，总是求值两侧表达式）。

### 8.2 中文版真实缺失的函数与章节

| 缺失内容 | 所属原版位置 | 说明 |
|----------|--------------|------|
| `Warning`、`Error`、`GetMods`、`GetModVersion`、`FunctionExists` | `Functions > General` | 控制台告警/错误、BepInEx Mod 版本检测与扩展函数存在性检查 |
| `Translate` | `Functions > Game Functions` | 游戏内置文本本地化查询 |
| `TriggerSexOrgasm` | `Functions > Game Functions` | 强制触发高潮（隐式置高潮值为 1） |
| `StopAudio` | `Functions > Audio` | 按 `Audio.Play()` 返回的 ID 停止音频（中文版缺失整个 `Audio` 全局函数小节） |
| `Common.FunctionExists` | `Objects > Common` | 对象方法存在性检查 |
| `EventListener` 整节 | `Objects > EventListener` | `CreateEventListener` / `CreateEventListenerLocal` 及 `_eventdata` / `_eventname` 说明 |
| `Inter-Mod Tutorial` 整章 | `Inter-Mod Tutorial` | BepInEx 插件向游戏注入设置菜单与扩展函数/对象的 C# 教程 |

### 8.3 分类错位与原版沿袭笔误

- **`GetLanguage()` 分类错位**：英文原版将其归在 `Game Functions` 下，中文版将其放在 `通用 (General Functions)` 下。
- **`GetImageReference(FilePath)` 返回值笔误**：英文原版与中文版均标注 `returns: null`，实际运行时返回 `String` 图像引用（沿袭原版文档笔误）。
- **`_stage.GameOver` 笔误**：`TriggerGameOver()` 说明中，英文原版与中文版均误写作 `_stage.GameOver`（正确字段应为 `_state.GameOver`）。

### 8.4 澄清：中文版实际并未缺失的条目

以下内容在旧版对照中被误传为“中文版缺失”，经核实 `docs/documentation_zh.html` **均已存在**：

- `for...in` 循环与 `break` 关键字（`documentation_zh.html:490-515`）
- `**`、`//`、`%`、`^`、`in` 操作符（`documentation_zh.html:416-425`）
- `&` vs `&&` 短路差异说明与示例（`documentation_zh.html:431-440`）
- `if` 括号性能 Tips（`if value == 0` 更快，`documentation_zh.html:2243-2259`）
