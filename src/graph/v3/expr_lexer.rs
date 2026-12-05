//! 内联 `.code` 表达式逃生舱（`ParamValue::Expr`）的轻量词法与语法预检

/// 校验内联 `.code` 表达式单行文本的基础词法合法性。
///
/// 拦截规则（仅对双引号字符串 `"..."` 外部生效）：
/// - 空串（`EMPTY_INLINE_EXPR`）与换行（`MULTILINE_INLINE_EXPR`）
/// - `#` 注释符号、`{` / `}` 花括号集合字面量
/// - 未配平的圆括号 `()`、方括号 `[]` 与未闭合字符串引号 `"`
/// - `.Destroy(` 禁用方法调用
/// - 非下标位置的 `[...]` 列表字面量（仅允许紧随可索引对象 `ident` / `)` / `]` 的下标 `target[...]`）
/// - 对 `//` 区分合法整除（左侧为操作数结尾、右侧紧跟操作数且无未间隔说明文本）与注释误用
pub fn validate_inline_expr_syntax(raw: &str) -> std::result::Result<(), (&'static str, String)> {
    if raw.trim().is_empty() {
        return Err((
            "EMPTY_INLINE_EXPR",
            "inline expression cannot be empty".to_string(),
        ));
    }
    if raw.contains('\n') || raw.contains('\r') {
        return Err((
            "MULTILINE_INLINE_EXPR",
            "inline expression cannot contain newlines".to_string(),
        ));
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum PrevToken {
        None,
        OperandEnd,
        OperatorOrPunct,
    }

    let chars: Vec<(usize, char)> = raw.char_indices().collect();
    let mut idx = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut prev_token = PrevToken::None;
    let mut prev_was_keyword_in = false;

    while idx < chars.len() {
        let (byte_pos, ch) = chars[idx];
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
                prev_token = PrevToken::OperandEnd;
                prev_was_keyword_in = false;
            }
            idx += 1;
            continue;
        }

        if ch.is_whitespace() {
            idx += 1;
            continue;
        }

        match ch {
            '"' => {
                in_string = true;
                escaped = false;
                prev_token = PrevToken::None;
                prev_was_keyword_in = false;
                idx += 1;
            }
            '#' => {
                return Err((
                    "INVALID_INLINE_EXPR",
                    "inline expression cannot contain `#` comment outside string literals"
                        .to_string(),
                ));
            }
            '{' | '}' => {
                return Err((
                    "INVALID_INLINE_EXPR",
                    "official .code does not support `{...}` brace literals; use CreateList(...) instead".to_string(),
                ));
            }
            '(' => {
                paren_depth += 1;
                prev_token = PrevToken::OperatorOrPunct;
                prev_was_keyword_in = false;
                idx += 1;
            }
            ')' => {
                if paren_depth == 0 {
                    return Err((
                        "INVALID_INLINE_EXPR",
                        "unmatched closing parenthesis `)` in inline expression".to_string(),
                    ));
                }
                paren_depth -= 1;
                prev_token = PrevToken::OperandEnd;
                prev_was_keyword_in = false;
                idx += 1;
            }
            '[' => {
                if prev_token != PrevToken::OperandEnd || prev_was_keyword_in {
                    return Err((
                        "INVALID_INLINE_EXPR",
                        "official .code does not support `[...]` list literals; use CreateList(...) instead".to_string(),
                    ));
                }
                bracket_depth += 1;
                prev_token = PrevToken::OperatorOrPunct;
                prev_was_keyword_in = false;
                idx += 1;
            }
            ']' => {
                if bracket_depth == 0 {
                    return Err((
                        "INVALID_INLINE_EXPR",
                        "unmatched closing bracket `]` in inline expression".to_string(),
                    ));
                }
                bracket_depth -= 1;
                prev_token = PrevToken::OperandEnd;
                prev_was_keyword_in = false;
                idx += 1;
            }
            '/' if chars.get(idx + 1).is_some_and(|(_, next)| *next == '/') => {
                if prev_token != PrevToken::OperandEnd || prev_was_keyword_in {
                    return Err((
                        "INVALID_INLINE_EXPR",
                        "`//` in .code is floor division, not a comment; check expression before `//`"
                            .to_string(),
                    ));
                }
                let after_byte = chars
                    .get(idx + 2)
                    .map_or(raw.len(), |(next_pos, _)| *next_pos);
                if !is_valid_floor_div_rhs(&raw[after_byte..]) {
                    return Err((
                        "INVALID_INLINE_EXPR",
                        "`//` in .code is floor division (comments must use `#` in RawCode, not `//`)"
                            .to_string(),
                    ));
                }
                prev_token = PrevToken::OperatorOrPunct;
                prev_was_keyword_in = false;
                idx += 2;
            }
            '.' => {
                let after_dot = chars
                    .get(idx + 1)
                    .map_or(raw.len(), |(next_pos, _)| *next_pos);
                let rest = &raw[after_dot..];
                if let Some(after_destroy) = rest.strip_prefix("Destroy")
                    && after_destroy.trim_start().starts_with('(')
                {
                    return Err((
                        "FORBIDDEN_METHOD_DESTROY",
                        "official .code has no .Destroy() method; release references by assigning null"
                            .to_string(),
                    ));
                }
                prev_token = PrevToken::OperatorOrPunct;
                prev_was_keyword_in = false;
                idx += 1;
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let start = byte_pos;
                let mut end_idx = idx + 1;
                while end_idx < chars.len()
                    && (chars[end_idx].1.is_ascii_alphanumeric() || chars[end_idx].1 == '_')
                {
                    end_idx += 1;
                }
                let end_byte = chars.get(end_idx).map_or(raw.len(), |(p, _)| *p);
                let word = &raw[start..end_byte];
                if word == "in" {
                    prev_token = PrevToken::OperatorOrPunct;
                    prev_was_keyword_in = true;
                } else {
                    prev_token = PrevToken::OperandEnd;
                    prev_was_keyword_in = false;
                }
                idx = end_idx;
            }
            c if c.is_ascii_digit() => {
                let mut end_idx = idx + 1;
                while end_idx < chars.len()
                    && (chars[end_idx].1.is_ascii_digit() || chars[end_idx].1 == '.')
                {
                    end_idx += 1;
                }
                prev_token = PrevToken::OperandEnd;
                prev_was_keyword_in = false;
                idx = end_idx;
            }
            ',' | '+' | '-' | '*' | '/' | '%' | '=' | '!' | '<' | '>' | '&' | '|' | '^' => {
                prev_token = PrevToken::OperatorOrPunct;
                prev_was_keyword_in = false;
                idx += 1;
            }
            _ => {
                prev_token = PrevToken::OperatorOrPunct;
                prev_was_keyword_in = false;
                idx += 1;
            }
        }
    }

    if in_string {
        return Err((
            "INVALID_INLINE_EXPR",
            "unterminated string literal `\"` in inline expression".to_string(),
        ));
    }
    if paren_depth != 0 {
        return Err((
            "INVALID_INLINE_EXPR",
            "unbalanced `(` in inline expression".to_string(),
        ));
    }
    if bracket_depth != 0 {
        return Err((
            "INVALID_INLINE_EXPR",
            "unbalanced `[` in inline expression".to_string(),
        ));
    }
    Ok(())
}

/// 检查 `//` 右侧是否像合法整除操作数，而非自然语言注释（如 `// divide by two`）
fn is_valid_floor_div_rhs(rest: &str) -> bool {
    let trimmed = rest.trim_start();
    let Some(first) = trimmed.chars().next() else {
        return false;
    };
    if first == '"' || first == '(' {
        return true;
    }
    if first == '+' || first == '-' || first == '!' {
        return is_valid_floor_div_rhs(&trimmed[first.len_utf8()..]);
    }
    if first.is_ascii_digit() {
        let end = trimmed
            .char_indices()
            .take_while(|(_, c)| c.is_ascii_alphanumeric() || *c == '_' || *c == '.')
            .last()
            .map_or(0, |(i, c)| i + c.len_utf8());
        let after_num = trimmed[end..].trim_start();
        return !starts_unseparated_prose(after_num);
    }
    if first.is_ascii_alphabetic() || first == '_' {
        let end = trimmed
            .char_indices()
            .take_while(|(_, c)| c.is_ascii_alphanumeric() || *c == '_')
            .last()
            .map_or(0, |(i, c)| i + c.len_utf8());
        let after_ident = trimmed[end..].trim_start();
        return !starts_unseparated_prose(after_ident);
    }
    false
}

fn starts_unseparated_prose(after_token: &str) -> bool {
    let Some(next) = after_token.chars().next() else {
        return false;
    };
    if matches!(
        next,
        '+' | '-'
            | '*'
            | '/'
            | '%'
            | '='
            | '!'
            | '<'
            | '>'
            | '&'
            | '|'
            | '^'
            | ','
            | ')'
            | ']'
            | '.'
            | '('
            | '['
    ) {
        return false;
    }
    if after_token.starts_with("in ")
        || after_token.starts_with("in\t")
        || after_token == "in"
    {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_inline_expr_lexer_accepts_valid_code_expressions() {
        for expr in [
            "timer / 2.5",
            "total // count",
            "10 // 3 + 1",
            "\"C:\\\\\" + name",
            "\"hash # inside string\" + \"// comment\"",
            "_state.Cosplay[\"Maid\"] == true",
            "data[index + 1] != null",
            "zone.Inside() & condition.Check()",
            "x in items",
        ] {
            assert!(
                validate_inline_expr_syntax(expr).is_ok(),
                "expected valid expression `{expr}` to pass"
            );
        }
    }

    #[test]
    fn test_inline_expr_lexer_rejects_illegal_constructs() {
        for bad in [
            "",
            "   ",
            "a +\nb",
            "x + 1 # comment",
            "\"unclosed",
            "\"escaped\\\"still open",
            "(a + b",
            "a + b)",
            "arr[0",
            "[1, 2, 3]",
            "x + [1]",
            "{a: 1}",
            "zone.Destroy()",
            "// leading comment",
            "1 + // mid comment",
            "x //",
            "x // explain what this does",
        ] {
            assert!(
                validate_inline_expr_syntax(bad).is_err(),
                "expected invalid expression `{bad}` to be rejected"
            );
        }
    }
}
