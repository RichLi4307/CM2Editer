# Knowledge Base Index

Source: `docs\documentation.html`
Total lines: 4683
Total parts: 6

| Part | Line Range | File |
|------|------------|------|
| 001 | 1-277 | `documentation_part_001.md` |
| 002 | 278-579 | `documentation_part_002.md` |
| 003 | 580-2639 | `documentation_part_003.md` |
| 004 | 2640-3606 | `documentation_part_004.md` |
| 005 | 3607-3781 | `documentation_part_005.md` |
| 006 | 3782-4683 | `documentation_part_006.md` |

## 转换失真说明

本知识库由 `docs/documentation.html` 自动转换拆分而来，阅读时请注意以下两类格式转换失真：

1. **示例代码中的单行注释符 `#` 丢失**：原始 HTML 使用 CSS 伪元素 `.comment::before { content: "#" }` 渲染 `.code` 块中的单行注释，HTML 转 Markdown 过程中 CSS 伪元素不会被导出，导致示例代码里的 `#` 丢失、注释文字可能裸露在行尾或独立成行（实际 `.code` 语法中必须以 `#` 开头）。
2. **`<i>_xxx</i>` 下划线斜体碰撞**：原始 HTML 中的 `<i>_args</i>`、`<i>_result</i>`、`<i>_eventdata</i>`、`<i>_eventname</i>` 等以下划线开头的标识符在转换为 Markdown `_..._` 斜体时发生碰撞，曾产生 `__args_`、`__result_`、`__eventdata_`、`__eventname_` 等损坏文本（`part_002` 与 `part_004` 中的已知实例已手动修复为反引号行内代码）。若在其他分片仍遇到疑似 `__xxx_` 的标识符，请务必以 `docs/documentation.html` 原文为准。
