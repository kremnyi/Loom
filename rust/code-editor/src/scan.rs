use loom_compiler::{SyntaxScan, TokenKind};

#[derive(Clone, Copy, PartialEq)]
enum Region {
    Code,
    Interpolation(u32),
    QuotedString,
    RawString,
    BlockComment,
}

const STACK_INLINE: usize = 8;

struct Stack {
    inline: [Region; STACK_INLINE],
    len: usize,
    overflow: Vec<Region>,
}

impl Stack {
    #[inline(always)]
    fn new() -> Self {
        Self { inline: [Region::Code; STACK_INLINE], len: 1, overflow: Vec::new() }
    }

    #[inline(always)]
    fn top(&self) -> Region {
        if self.len <= STACK_INLINE {
            self.inline[self.len - 1]
        } else {
            self.overflow[self.len - STACK_INLINE - 1]
        }
    }

    #[inline(always)]
    fn push(&mut self, region: Region) {
        if self.len < STACK_INLINE {
            self.inline[self.len] = region;
        } else {
            self.overflow.push(region);
        }
        self.len += 1;
    }

    #[inline(always)]
    fn pop(&mut self) {
        if self.len > STACK_INLINE {
            self.overflow.pop();
        }
        self.len -= 1;
    }

    #[inline(always)]
    fn set_top(&mut self, region: Region) {
        if self.len <= STACK_INLINE {
            self.inline[self.len - 1] = region;
        } else {
            self.overflow[self.len - STACK_INLINE - 1] = region;
        }
    }

    #[inline(always)]
    fn reset(&mut self) {
        if self.len > STACK_INLINE {
            self.overflow.clear();
        }
        self.inline[0] = Region::Code;
        self.len = 1;
    }
}

/// Whether the cursor (a UTF-16 offset) is inside a string of Loom source.
pub fn is_in_string(units: &[u16], cursor: usize) -> bool {
    let limit = cursor.min(units.len());
    let units = &units[..limit];
    let mut stack = Stack::new();
    let mut i = 0;
    while i < limit {
        match stack.top() {
            Region::Code => {
                while i < limit && units[i] != 34 && units[i] != 47 {
                    i += 1;
                }
                if i >= limit {
                    break;
                }
                if units[i] == 47 {
                    let next = if i + 1 < limit { units[i + 1] } else { 0 };
                    if next == 47 {
                        i += 2;
                        while i < limit && units[i] != 10 {
                            i += 1;
                        }
                        if i >= limit {
                            return false;
                        }
                        i += 1;
                    } else if next == 42 {
                        stack.push(Region::BlockComment);
                        i += 2;
                    } else {
                        i += 1;
                    }
                } else if i + 2 < limit && units[i + 1] == 34 && units[i + 2] == 34 {
                    stack.push(Region::RawString);
                    i += 3;
                } else {
                    stack.push(Region::QuotedString);
                    i += 1;
                }
            }
            Region::Interpolation(depth) => {
                while i < limit {
                    let c = units[i];
                    if c == 10 || c == 34 || c == 40 || c == 41 || c == 47 {
                        break;
                    }
                    i += 1;
                }
                if i >= limit {
                    break;
                }
                let c = units[i];
                if c == 10 {
                    stack.reset();
                    i += 1;
                } else if c == 47 {
                    let next = if i + 1 < limit { units[i + 1] } else { 0 };
                    if next == 47 {
                        i += 2;
                        while i < limit && units[i] != 10 {
                            i += 1;
                        }
                        if i >= limit {
                            return false;
                        }
                        stack.reset();
                        i += 1;
                    } else if next == 42 {
                        stack.push(Region::BlockComment);
                        i += 2;
                    } else {
                        i += 1;
                    }
                } else if c == 34 {
                    if i + 2 < limit && units[i + 1] == 34 && units[i + 2] == 34 {
                        stack.push(Region::RawString);
                        i += 3;
                    } else {
                        stack.push(Region::QuotedString);
                        i += 1;
                    }
                } else if c == 40 {
                    stack.set_top(Region::Interpolation(depth + 1));
                    i += 1;
                } else if depth > 1 {
                    stack.set_top(Region::Interpolation(depth - 1));
                    i += 1;
                } else {
                    stack.pop();
                    i += 1;
                }
            }
            Region::QuotedString => {
                while i < limit {
                    let c = units[i];
                    if c == 10 || c == 34 || c == 92 {
                        break;
                    }
                    i += 1;
                }
                if i >= limit {
                    break;
                }
                let c = units[i];
                if c == 10 {
                    stack.reset();
                    i += 1;
                } else if c == 34 {
                    stack.pop();
                    i += 1;
                } else if i + 1 < limit {
                    let next = units[i + 1];
                    if next == 40 {
                        stack.push(Region::Interpolation(1));
                    }
                    i += if next == 10 { 1 } else { 2 };
                } else {
                    i += 1;
                }
            }
            Region::RawString => {
                while i < limit && units[i] != 34 {
                    i += 1;
                }
                if i >= limit {
                    break;
                }
                if i + 2 < limit && units[i + 1] == 34 && units[i + 2] == 34 {
                    stack.pop();
                    i += 3;
                } else {
                    i += 1;
                }
            }
            Region::BlockComment => {
                while i < limit && units[i] != 42 {
                    i += 1;
                }
                if i >= limit {
                    break;
                }
                if i + 1 < limit && units[i + 1] == 47 {
                    stack.pop();
                    i += 2;
                } else {
                    i += 1;
                }
            }
        }
    }
    matches!(stack.top(), Region::QuotedString | Region::RawString)
}

/// Whether a Loom source has `import <library>` outside every brace.
pub fn imports(library: &str, source: &str) -> bool {
    if !source.contains("import") {
        return false;
    }
    let tokens = SyntaxScan::new(source, false).tokens;
    let mut depth = 0usize;
    let mut i = 0;
    while i < tokens.len() {
        match &tokens[i].kind {
            TokenKind::Symbol("{") => depth += 1,
            TokenKind::Symbol("}") => depth = depth.saturating_sub(1),
            TokenKind::Ident(word) if depth == 0 && word == "import" => {
                if let Some(TokenKind::Ident(name)) = tokens.get(i + 1).map(|token| &token.kind) {
                    let aliased = matches!(tokens.get(i + 2).map(|token| &token.kind), Some(TokenKind::Ident(from)) if from == "from")
                        && matches!(tokens.get(i + 3).map(|token| &token.kind), Some(TokenKind::String(_)));
                    if aliased {
                        i += 4;
                        continue;
                    }
                    if name == library {
                        return true;
                    }
                    i += 2;
                    continue;
                }
                if matches!(tokens.get(i + 1).map(|token| &token.kind), Some(TokenKind::String(_))) {
                    i += 2;
                    continue;
                }
            }
            TokenKind::Ident(word)
                if depth == 0
                    && matches!(word.as_str(), "state" | "let" | "var" | "component" | "on")
                    && matches!(tokens.get(i + 1).map(|token| &token.kind), Some(TokenKind::Ident(_))) =>
            {
                i += 2;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    false
}
