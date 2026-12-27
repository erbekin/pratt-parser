# Pratt Parser Reference

This document explains how `pratt-parser` turns a stream of `Token`s into an `Expr` AST using top-down operator precedence parsing (a **Pratt parser**).

Relevant files:
- [`src/token.rs`](../src/token.rs) — `Token` definitions and binding powers (`lp`, `rp`, `np`).
- [`src/parser.rs`](../src/parser.rs) — `Parser::expr`, `Parser::nud`, and `Parser::led`.
- [`src/expr.rs`](../src/expr.rs) — Decoupled AST (`Expr`, `BinOp`, `UnaryOp`).

---

## 1. Core Idea & Loop

A Pratt parser treats every operator as a tug-of-war over neighboring expressions. Higher numbers mean stronger pull.

The entire parser is driven by three functions in `src/parser.rs`:

```rust
// Parse an expression whose operators pull strictly harder than `limit`.
fn expr(&mut self, limit: isize) -> anyhow::Result<Expr> {
    let mut left = Box::new(self.nud()?);
    while self.peek().ok_or(self.error("unexpected eof"))?.lp() > limit {
        left = Box::new(self.led(*left)?);
    }
    Ok(*left)
}
```

1. **`nud()` (*null denotation*)** — parses a token with **nothing to its left**: literals, identifiers, unary prefix operators (`-`, `!`), grouping `(e)` / unit `()`, blocks `{ ... }`, and keywords (`let`, `if`, `while`, `echo`).
2. **`led(left)` (*left denotation*)** — parses a token that **consumes an already-parsed `left`** expression: binary operators (`+`, `-`, `*`, comparisons, equality), assignment (`=`), and postfix function calls (`(`).
3. **`expr(limit)`** — calls `nud()` once, then repeatedly checks if the next token's left binding power (`lp()`) is **strictly greater than** `limit`. If it is, that token steals `left` via `led(left)`. Otherwise, `expr` stops and returns `left` to its caller.

The parser entry point is `self.expr(0)?`, followed by asserting `Token::Eof`.

---

## 2. Binding Powers: `lp`, `rp`, and `np`

Defined on `Token` in `src/token.rs`:

- **`lp()` (left binding power):** How hard a token pulls on the expression to its **left** when peeked by `expr(limit)`.
- **`rp()` (right binding power):** The `limit` passed into `self.expr(op.rp())` when an infix/postfix operator parses its **right** operand (or argument list).
- **`np()` (null/prefix binding power):** The `limit` passed into `self.expr(tok.np())` when a prefix/nud token parses what follows it.

### Why `np()` is needed

The same token can play completely different roles in `nud()` vs. `led()`, requiring different binding powers:

| Token | Role in `led()` (`lp` / `rp`) | Role in `nud()` (`np`) | Why they differ |
| --- | --- | --- | --- |
| `-` (`Minus`) | Binary subtraction (`30` / `30`) | Unary negation (`40`) | `-2 * 3` must parse as `(-2) * 3`, while `1 - 2 * 3` must parse as `1 - (2 * 3)`. |
| `(` (`LParen`) | Postfix call (`70` / `0`) | Grouping (`-990`) | `1 + f(2)` needs high `lp` so `(` binds tighter than `+`. Inside `(1 + 2)`, `np` must be very low so `+` and `=` are parsed before `)`. |
| `!` (`Bang`) | Never infix (`-990`) | Unary logical not (`40`) | Prevents `!` from triggering `led`, while `!a == b` parses as `(!a) == b`. |
| `if`, `while`, `let`, `echo`, `{` | Never infix (`-990` to `-992`) | Sub-expression (`0`) | Stops outer expressions at keywords/delimiters while letting the construct parse a full inner expression. |

### Precedence Table (`src/token.rs`)

| Token(s) | `lp()` | `rp()` | `np()` | Role |
| --- | ---: | ---: | ---: | --- |
| `Eof` | `-1000` | `-1000` | `-1000` | End-of-stream sentinel |
| `Echo`, `Comma` | `-992` | `-992` | `0` / `-992` | Delimiter / prefix `echo` |
| `Let` | `-991` | `-991` | `0` | Binding keyword |
| `)`, `}`, `{`, `else`, `using`, `do`, `if`, `while`, `!` | `-990` | `-990` (`0` for `if`/`while`) | see `token.rs` (`40` for `!`, `0` for `{`/`if`/`while`) | Delimiters / prefix keywords |
| `;` (`Semicolon`) | `-10` | `-10` | `-10` | Statement separator in blocks |
| `IntLiteral`, `FloatLiteral`, `StringLiteral`, `Ident`, `True`, `False` | `0` | `0` | `0` | Atoms (`nud` only) |
| `=` (`Equal`) | `10` | `9` | `10` | Assignment (**right-associative**) |
| `==`, `!=` | `20` | `20` | `20` | Equality (left-associative) |
| `<`, `<=`, `>`, `>=` | `25` | `25` | `25` | Comparisons (left-associative) |
| `+`, `-` | `30` | `30` | `30` / `40` | Additive (left-assoc); unary `-` has `np = 40` |
| `*` | `40` | `40` | `40` | Multiplicative (left-associative) |
| `(` (`LParen`) | `70` | `0` | `-990` | Postfix call (tightest) / grouping |

---

## 3. Token → AST Mapping

The AST (`src/expr.rs`) is decoupled from `Token` via `BinOp` and `UnaryOp`.

### Handled by `nud()`
- Literals (`IntLiteral`, `FloatLiteral`, `StringLiteral`, `True`, `False`) → `Expr::Literal(...)`
- `Ident` → `Expr::GetVar(const_id)`
- `-` / `!` → `Expr::Unary(expr, UnaryOp::Neg | UnaryOp::Not)`
- `()` → `Expr::Literal(Value::Unit)`; `(expr)` → `Expr::Grouping(expr)`
- `{ ... }` → `Expr::Block(items)` (via `parse_block_items`)
- `let name` → `Expr::DefVar(DefVarState::Uninit(name))`
- `let name(p1, p2)` → `Expr::DefFunc(DefFuncState::Unbodied(name, params))`
- `if cond { ... } else { ... }` → `Expr::If(cond, then_body, else_body)`
- `while cond [using { ... }] do { ... }` → `Expr::While { cond, using, body }`
- `echo expr` → prints AST during parsing and evaluates to `expr`

### Handled by `led(left)`
- `*`, `+`, `-`, `==`, `!=`, `<`, `<=`, `>`, `>=` → `Expr::Binary(left, right, BinOp::*)`
- `=` → checks `left`:
  - `Expr::GetVar(id)` → `Expr::SetVar(id, rhs)`
  - `Expr::DefVar(Uninit(id))` → `Expr::DefVar(Init(id, rhs))`
  - `Expr::DefFunc(Unbodied(name, params))` → `Expr::DefFunc(Bodied(name, params, rhs))`
  - anything else → `ParseError: illegal assignment target`
- `(` → parses comma-separated args with `expr(0)` until `)` → `Expr::Call(left, args)`

---

## 4. Trace Examples

### Trace 1: Precedence, Unary, and Postfix Call

Input: `1 + -f(2) * 3`

```text
expr(0):
  left = nud()                               // Int(1)
  peek '+' (lp 30 > 0) -> led(1):
    consume '+'
    rhs = expr(30):                          // '+' rp = 30
      left = nud():
        consume '-'
        e = expr(40):                        // unary '-' np = 40
          left = nud()                       // GetVar(f)
          peek '(' (lp 70 > 40) -> led(f):
            consume '('
            arg = expr(0):                   // '(' rp = 0
              left = nud()                   // Int(2)
              peek ')' (lp -990 > 0? FALSE)
              return 2
            consume ')'
            return Call(f, [2])
          peek '*' (lp 40 > 40? FALSE)       // stops! unary '-' binds to f(2), not f(2) * 3
          return Call(f, [2])
        return Unary(Neg, Call(f, [2]))
      peek '*' (lp 40 > 30) -> led(Unary(Neg, Call(f, [2]))):
        consume '*'
        rhs = expr(40):                      // '*' rp = 40
          left = nud()                       // Int(3)
          peek EOF (lp -1000 > 40? FALSE)
          return 3
        return Binary(Unary(Neg, Call(f, [2])), 3, Mul)
      peek EOF (lp -1000 > 30? FALSE)
      return Binary(Unary(Neg, Call(f, [2])), 3, Mul)
    return Binary(1, Binary(Unary(Neg, Call(f, [2])), 3, Mul), Add)
```

Result: `(1 + ((- call(f)[2]) * 3))`

### Trace 2: Keyword Delimiters in `while`

Input: `while t < 5 using { let t = 0 } do { t = t + 1 }`

```text
expr(0) -> nud() sees Token::While:
  cond = expr(0):                            // While np = 0
    left = nud()                             // GetVar(t)
    peek '<' (lp 25 > 0) -> led(t):
      consume '<'
      rhs = expr(25):                        // '<' rp = 25
        left = nud()                         // Int(5)
        peek 'using' (lp -990 > 25? FALSE)   // stops!
        return 5
      return Binary(t, 5, Lt)
    peek 'using' (lp -990 > 0? FALSE)        // stops!
    return Binary(t, 5, Lt)

  try_eat(Using) == true
  consume_if(LBrace)
  using = parse_block_items():
    expr(0) -> nud() sees Token::Let -> DefVar::Uninit(t)
    peek '=' (lp 10 > 0) -> led(DefVar::Uninit(t)):
      consume '='
      rhs = expr(9) -> Int(0) (stops at '}' lp -990)
      return DefVar::Init(t, 0)
    consume '}'
    return [DefVar::Init(t, 0)]

  consume_if(Do)
  consume_if(LBrace)
  body = parse_block_expr():
    expr(0) -> SetVar(t, Binary(t, 1, Add))  // stops at '}' lp -990
    consume '}'
    return Block([SetVar(t, Binary(t, 1, Add))])

  return Expr::While { cond, using: Some(...), body }
```

Because `using`, `do`, and `}` all have `lp = -990`, `self.expr(...)` stops at the exact right boundary with no special-case lookahead inside `expr`.

---

## 5. Associativity Cases

Associativity is controlled by comparing `lp()` and `rp()` inside the loop condition `peek.lp() > limit` (where `limit = op.rp()`).

### Left-Associative (`rp == lp`)

Input: `1 + 2 + 3` (`+` has `lp = 30`, `rp = 30`)

```text
expr(0):
  left = nud()                        // 1
  peek '+' (30 > 0) -> led(1):
    consume '+'
    rhs = expr(30):                   // limit = rp = 30
      left = nud()                    // 2
      peek '+' (30 > 30? FALSE)       // stops!
      return 2
    return (1 + 2)                    // new `left` in expr(0)

  peek '+' (30 > 0) -> led((1 + 2)):
    consume '+'
    rhs = expr(30):
      left = nud()                    // 3
      peek EOF (-1000 > 30? FALSE)
      return 3
    return ((1 + 2) + 3)

  return ((1 + 2) + 3)
```

Result: **`((1 + 2) + 3)`**

### Right-Associative (`rp < lp`)

Input: `a = b = 5` (`=` has `lp = 10`, `rp = 9`)

```text
expr(0):
  left = nud()                        // GetVar(a)
  peek '=' (10 > 0) -> led(a):
    consume '='
    rhs = expr(9):                    // limit = rp = 9
      left = nud()                    // GetVar(b)
      peek '=' (10 > 9? TRUE!)        // inner call keeps going!
      -> led(b):
        consume '='
        rhs = expr(9):
          left = nud()                // Int(5)
          peek EOF (-1000 > 9? FALSE)
          return 5
        return SetVar(b, 5)
      peek EOF (-1000 > 9? FALSE)
      return SetVar(b, 5)
    return SetVar(a, SetVar(b, 5))

  return SetVar(a, SetVar(b, 5))
```

Result: **`(a = (b = 5))`**

### Pitfall: `rp > lp`

If `rp > lp` (for example, `Token::Equal` previously had `lp = 2, rp = 10`), the inner check `peek.lp() > op.rp()` is `2 > 10` which is **still false**. So it behaves **left-associatively**: `a = b = 5` parses as `(a = b) = 5` and fails with `illegal assignment target`.

Rule of thumb:
- **Left-associative:** `rp == lp`
- **Right-associative:** `rp == lp - 1` (strictly less than `lp`, and still above lower-precedence operators)

---

## 6. Checklist for Adding a New Operator or Construct

1. **`src/token.rs`:** Add the `Token` variant, `Display` arm, lexer rule (or keyword match in `identifier`), and `lp()` / `rp()` / `np()` values.
2. **`src/expr.rs`:** Add the `BinOp`, `UnaryOp`, or `Expr` variant and its `Display` arm.
3. **`src/parser.rs`:** Handle it in `nud()` (prefix/atoms/keywords) and/or `led()` (infix/postfix).
4. **`src/runtime.rs`:** Evaluate the new AST variant or operator (exhaustive match).
