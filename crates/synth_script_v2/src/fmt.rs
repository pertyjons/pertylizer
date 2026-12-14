//! `yamsfmt` — the canonical formatter (decision #7, #11).
//!
//! One canonical form, no config, no opt-out. The formatter renders from the
//! AST, so it is **not** an optimizer (it preserves `2 * 3`, never folds) and it
//! emits the *minimal necessary* parentheses rather than preserving the
//! author's — full author-paren + lossless-trivia preservation is the deferred
//! rowan-CST path (decision #11). Comments are reattached by line: an own-line
//! comment leads the following statement (a leading comment block is always
//! followed by exactly one blank line before its statement); a trailing comment
//! stays on its code line and never forces a blank line. The final `out`
//! statement is set off by a blank line whenever any code precedes it, so the end
//! of the program is visually clear (a lone `out` gets none).
//!
//! Header statements (`src` bindings and `arr` const tables) are emitted in
//! source order — they are not reordered relative to each other — so per-line
//! comment attachment stays sound when the two kinds are interleaved.
//!
//! `format` is idempotent: `format(format(x)) == format(x)`.
//!
//! **v1 limitations** (follow-ups, not silent): long statements are **not**
//! wrapped — each renders on a single line (the spec's 80-column wrapping is
//! unimplemented); and a comment in the *middle* of a multi-line input
//! statement is relocated rather than kept in place (the CST would fix both).

use crate::ast::{BinaryOp, BodyStmt, Expr, ModuleRef, OutChannel, Program, UnaryOp};
use crate::diag::Diagnostic;
use crate::parser::parse;

/// Format YAMS source into its canonical form, or return the diagnostics if it
/// does not parse (the caller keeps the raw text, per the spec).
///
/// # Errors
/// Returns the collected diagnostics when the source has any parse error.
pub fn format(src: &str) -> Result<String, Vec<Diagnostic>> {
    let (program, diags) = parse(src);
    if diags.iter().any(Diagnostic::is_error) {
        return Err(diags);
    }
    let comments = scan_comments(src);
    let lines = LineMap::new(src);
    Ok(render(&program, src, &comments, &lines))
}

// ---- comments + line mapping ----------------------------------------------

struct Comment {
    line: usize,
    own_line: bool,
    text: String,
}

/// Scan `#` comments outside double-quoted string literals. Text is
/// canonicalized to `# <content>`.
fn scan_comments(src: &str) -> Vec<Comment> {
    let bytes = src.as_bytes();
    let mut comments = Vec::new();
    let mut line = 0usize;
    let mut line_start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                line += 1;
                i += 1;
                line_start = i;
            }
            b'"' => {
                // Skip string literal content so `#` inside a param label/tooltip
                // is never mistaken for a comment. Strings are single-line (v1).
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' && bytes[i] != b'\n' {
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == b'"' {
                    i += 1;
                }
            }
            b'#' => {
                let own_line = src[line_start..i].trim().is_empty();
                let end = src[i..].find('\n').map_or(src.len(), |n| i + n);
                let content = src[i + 1..end].trim();
                let text = if content.is_empty() {
                    "#".to_string()
                } else {
                    format!("# {content}")
                };
                comments.push(Comment {
                    line,
                    own_line,
                    text,
                });
                i = end;
            }
            _ => i += 1,
        }
    }
    comments
}

/// Maps a byte offset to its 0-based line number.
struct LineMap {
    starts: Vec<usize>,
}

impl LineMap {
    fn new(src: &str) -> Self {
        let mut starts = vec![0usize];
        for (i, b) in src.bytes().enumerate() {
            if b == b'\n' {
                starts.push(i + 1);
            }
        }
        Self { starts }
    }

    fn line_of(&self, offset: u32) -> usize {
        self.starts
            .partition_point(|&s| s <= offset as usize)
            .saturating_sub(1)
    }
}

// ---- rendering ------------------------------------------------------------

enum Stmt {
    Binding {
        start: u32,
        sline: usize,
        eline: usize,
        text: String,
    },
    Body {
        sline: usize,
        eline: usize,
        text: String,
    },
}

fn render(program: &Program, src: &str, comments: &[Comment], lines: &LineMap) -> String {
    // Build the canonical statement list with original source line ranges (for
    // comment attachment) and rendered text.
    let mut stmts: Vec<Stmt> = Vec::new();
    for b in &program.bindings {
        stmts.push(Stmt::Binding {
            start: b.span.start,
            sline: lines.line_of(b.span.start),
            eline: lines.line_of(b.span.end),
            text: format!("src {} = {}", b.alias.name, render_address(&b.address)),
        });
    }
    for a in &program.arrays {
        let elems: Vec<String> = a.elements.iter().map(render_expr).collect();
        stmts.push(Stmt::Binding {
            start: a.span.start,
            sline: lines.line_of(a.span.start),
            eline: lines.line_of(a.span.end),
            text: format!("arr {} = [{}]", a.name.name, elems.join(", ")),
        });
    }
    for s in &program.states {
        stmts.push(Stmt::Binding {
            start: s.span.start,
            sline: lines.line_of(s.span.start),
            eline: lines.line_of(s.span.end),
            text: format!("state {} = {}", s.name.name, render_expr(&s.init)),
        });
    }
    for p in &program.params {
        // If `[min, max]` follows a default expression ending in a bare
        // identifier (e.g. `param phase = (pi) [0, tau]`), keep parentheses so
        // the parser does not treat `[` as array indexing on that identifier.
        let default_str = if p.range.is_some() && ends_with_var(&p.default) {
            format!("({})", render_expr(&p.default))
        } else {
            render_expr(&p.default)
        };
        let mut text = format!("param {} = {default_str}", p.name.name);
        if let Some((min, max)) = &p.range {
            text.push_str(&format!(" [{}, {}]", render_expr(min), render_expr(max)));
        }
        // YAMS string literals have no escape sequences; emit raw content
        // inside quotes rather than Rust `Debug` escaping (which doubles `\`).
        if let Some(label) = &p.label {
            text.push_str(&format!(" \"{label}\""));
        }
        if let Some(tooltip) = &p.tooltip {
            text.push_str(&format!(" \"{tooltip}\""));
        }
        if let Some(tok) = p.unit.canonical_token() {
            text.push_str(&format!(" unit {tok}"));
        } else if let Some(raw) = raw_unit_token(src, p.span) {
            text.push_str(&format!(" unit {raw}"));
        }
        // `parse_param_decl` extends `p.span.end` to the terminating separator
        // (`\n`/`;`), which may sit on the next line; trim trailing separators
        // so a trailing comment on the `param` line matches `eline`.
        let mut param_end = (p.span.end as usize).min(src.len());
        let param_start = p.span.start as usize;
        while param_end > param_start
            && matches!(src.as_bytes()[param_end - 1], b'\n' | b'\r' | b';')
        {
            param_end -= 1;
        }
        stmts.push(Stmt::Binding {
            start: p.span.start,
            sline: lines.line_of(p.span.start),
            eline: lines.line_of(param_end as u32),
            text,
        });
    }
    for d in &program.delays {
        stmts.push(Stmt::Binding {
            start: d.span.start,
            sline: lines.line_of(d.span.start),
            eline: lines.line_of(d.span.end),
            text: format!("delay {}[{}]", d.name.name, render_expr(&d.len)),
        });
    }
    // Header declarations are separate AST lists; sort by original byte offset
    // so interleaved `src`/`arr`/`state`/`param` (even on one line) keep exact
    // author order and monotonically non-decreasing `sline` for comment attachment.
    stmts.sort_by_key(|s| match s {
        Stmt::Binding { start, .. } => *start,
        Stmt::Body { .. } => u32::MAX,
    });
    let body_start = stmts.len();
    for stmt in &program.body {
        let (sline, eline, text) = match stmt {
            BodyStmt::Local(l) => (
                lines.line_of(l.span.start),
                lines.line_of(l.span.end),
                format!("let {} = {}", l.name.name, render_expr(&l.expr)),
            ),
            BodyStmt::Assign(a) => (
                lines.line_of(a.span.start),
                lines.line_of(a.span.end),
                format!("{} = {}", a.name.name, render_expr(&a.expr)),
            ),
            BodyStmt::DelayWrite(w) => (
                lines.line_of(w.span.start),
                lines.line_of(w.span.end),
                format!("delay_write({}, {})", w.name.name, render_expr(&w.expr)),
            ),
        };
        stmts.push(Stmt::Body { sline, eline, text });
    }
    // Output statement(s): a mono `out`, or the `out.left`/`out.right` pair.
    let out_start = stmts.len();
    for o in &program.outputs {
        let kw: std::borrow::Cow<str> = match o.channel {
            OutChannel::Mono => "out".into(),
            OutChannel::Left => "out.left".into(),
            OutChannel::Right => "out.right".into(),
            OutChannel::Pitch => "out.pitch".into(),
            OutChannel::Vel => "out.vel".into(),
            OutChannel::Dur => "out.dur".into(),
            OutChannel::Gate => "out.gate".into(),
            // Numbered CV output ports render bare: `out1`..`out4`.
            OutChannel::Out(n) => format!("out{}", n + 1).into(),
        };
        stmts.push(Stmt::Body {
            sline: lines.line_of(o.span.start),
            eline: lines.line_of(o.span.end),
            text: format!("{kw} = {}", render_expr(&o.expr)),
        });
    }

    // The blank line that sets off the output block goes before the first `out`.
    let out_index = (!program.outputs.is_empty()).then_some(out_start);

    let mut out: Vec<String> = Vec::new();
    let mut next = 0usize; // index into comments (sorted by line)
    for (i, stmt) in stmts.iter().enumerate() {
        let (Stmt::Binding {
            sline, eline, text, ..
        }
        | Stmt::Body { sline, eline, text }) = stmt;
        let (sline, eline) = (*sline, *eline);
        // Exactly one blank line between the `src` header and the body.
        if i == body_start && body_start > 0 {
            out.push(String::new());
        }
        // Set the final `out` off with a blank line when any code precedes it, so
        // the end of the program is visually clear. Skipped if a blank is already
        // there (e.g. the src/body separator) to avoid doubling.
        if Some(i) == out_index && i > 0 && out.last().is_some_and(|l| !l.is_empty()) {
            out.push(String::new());
        }
        // Own-line comments that precede this statement, then exactly one blank
        // line separating the comment block from the statement it documents.
        let mut led_by_comment = false;
        while next < comments.len() && comments[next].own_line && comments[next].line < sline {
            out.push(comments[next].text.clone());
            next += 1;
            led_by_comment = true;
        }
        if led_by_comment {
            out.push(String::new());
        }
        // The statement, plus a trailing comment if one sits on its last line.
        let mut line = text.clone();
        if next < comments.len() && !comments[next].own_line && comments[next].line == eline {
            line.push_str("  ");
            line.push_str(&comments[next].text);
            next += 1;
        }
        out.push(line);
    }
    // Any remaining own-line comments (after the last statement).
    while next < comments.len() {
        out.push(comments[next].text.clone());
        next += 1;
    }

    let mut result = out.join("\n");
    result.push('\n');
    result
}

fn render_address(addr: &ModuleRef) -> String {
    match addr.instance {
        Some(n) => format!("{}-{}.{}", addr.module, n, addr.member),
        None => format!("{}.{}", addr.module, addr.member),
    }
}

#[derive(Clone, Copy)]
enum Assoc {
    Left,
    Right,
    None,
}

fn binary_assoc(op: BinaryOp) -> Assoc {
    match op {
        BinaryOp::Pow => Assoc::Right,
        BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Gt | BinaryOp::Le | BinaryOp::Ge => {
            Assoc::None
        }
        BinaryOp::Add
        | BinaryOp::Sub
        | BinaryOp::Mul
        | BinaryOp::Div
        | BinaryOp::Rem
        | BinaryOp::And
        | BinaryOp::Or => Assoc::Left,
    }
}

/// Recover an unrecognized (forward-compatible) `unit <token>` spelling from
/// the parameter declaration's source slice when `ParameterUnit` mapped it to
/// `None`.
fn raw_unit_token(src: &str, span: crate::span::Span) -> Option<String> {
    let start = span.start as usize;
    let end = (span.end as usize).min(src.len());
    let slice = src.get(start..end)?;
    let (tokens, _) = crate::lexer::lex(slice);
    let non_sep: Vec<&crate::lexer::TokenKind> = tokens
        .iter()
        .map(|t| &t.kind)
        .filter(|k| {
            !matches!(
                k,
                crate::lexer::TokenKind::Sep | crate::lexer::TokenKind::Eof
            )
        })
        .collect();
    if non_sep.len() >= 2
        && matches!(
            non_sep[non_sep.len() - 2],
            crate::lexer::TokenKind::Ident(k) if k == "unit"
        )
        && let crate::lexer::TokenKind::Ident(tok) = non_sep[non_sep.len() - 1]
    {
        return Some(tok.clone());
    }
    None
}

/// Whether rendering `e` ends in an unparenthesized bare identifier token,
/// which would be misparsed as array indexing if followed immediately by `[`.
fn ends_with_var(e: &Expr) -> bool {
    match e {
        Expr::Var { .. } => true,
        Expr::Unary { rhs, .. } => !needs_parens(rhs, 8, false, Assoc::Right) && ends_with_var(rhs),
        Expr::Binary { op, rhs, .. } => {
            !needs_parens(rhs, prec(e), false, binary_assoc(*op)) && ends_with_var(rhs)
        }
        Expr::Ternary { els, .. } => ends_with_var(els),
        Expr::Number { .. } | Expr::Call { .. } | Expr::Index { .. } | Expr::Error { .. } => false,
    }
}

fn render_expr(e: &Expr) -> String {
    match e {
        Expr::Number { value, unit, .. } => render_number(*value, *unit),
        Expr::Var { name, .. } => name.clone(),
        Expr::Call { name, args, .. } => {
            let rendered: Vec<String> = args.iter().map(render_expr).collect();
            format!("{name}({})", rendered.join(", "))
        }
        Expr::Index { name, index, .. } => format!("{name}[{}]", render_expr(index)),
        Expr::Unary { op, rhs, .. } => {
            let sym = match op {
                UnaryOp::Neg => "-",
                UnaryOp::Not => "!",
            };
            // Unary is right-associative at level 8 (`--x` parses as `-(-x)`),
            // so avoid redundant parens around nested unary operands that would
            // double parser descent depth on long unary chains.
            format!("{sym}{}", child(rhs, 8, false, Assoc::Right))
        }
        Expr::Binary { op, lhs, rhs, .. } => {
            let p = prec(e);
            let assoc = binary_assoc(*op);
            let ls = child(lhs, p, true, assoc);
            let rs = child(rhs, p, false, assoc);
            format!("{ls} {} {rs}", binary_symbol(*op))
        }
        Expr::Ternary {
            cond, then, els, ..
        } => {
            // Ternary is right-associative at level 1: a ternary in `cond`
            // must be parenthesized (`Assoc::Right` parenthesizes an equal-prec
            // left child), while `then` and `els` parse full `expr`/`ternary`.
            format!(
                "{} ? {} : {}",
                child(cond, 1, true, Assoc::Right),
                render_expr(then),
                render_expr(els)
            )
        }
        Expr::Error { .. } => "0".to_string(),
    }
}

fn needs_parens(e: &Expr, parent_prec: u8, is_left: bool, assoc: Assoc) -> bool {
    let cp = prec(e);
    cp < parent_prec
        || (cp == parent_prec
            && match assoc {
                Assoc::Left => !is_left,
                Assoc::Right => is_left,
                Assoc::None => true,
            })
}

/// Render `e` as a child at the given parent precedence, adding parentheses
/// only when precedence/associativity require them.
fn child(e: &Expr, parent_prec: u8, is_left: bool, assoc: Assoc) -> String {
    let s = render_expr(e);
    if needs_parens(e, parent_prec, is_left, assoc) {
        format!("({s})")
    } else {
        s
    }
}

fn prec(e: &Expr) -> u8 {
    match e {
        Expr::Ternary { .. } => 1,
        Expr::Binary { op, .. } => match op {
            BinaryOp::Or => 2,
            BinaryOp::And => 3,
            BinaryOp::Eq | BinaryOp::Ne => 4,
            BinaryOp::Lt | BinaryOp::Gt | BinaryOp::Le | BinaryOp::Ge => 5,
            BinaryOp::Add | BinaryOp::Sub => 6,
            BinaryOp::Mul | BinaryOp::Div | BinaryOp::Rem => 7,
            BinaryOp::Pow => 9,
        },
        Expr::Unary { .. } => 8,
        Expr::Number { .. }
        | Expr::Var { .. }
        | Expr::Call { .. }
        | Expr::Index { .. }
        | Expr::Error { .. } => 10,
    }
}

fn binary_symbol(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add => "+",
        BinaryOp::Sub => "-",
        BinaryOp::Mul => "*",
        BinaryOp::Div => "/",
        BinaryOp::Rem => "%",
        BinaryOp::Pow => "^",
        BinaryOp::Eq => "==",
        BinaryOp::Ne => "!=",
        BinaryOp::Lt => "<",
        BinaryOp::Gt => ">",
        BinaryOp::Le => "<=",
        BinaryOp::Ge => ">=",
        BinaryOp::And => "&&",
        BinaryOp::Or => "||",
    }
}

fn render_number(value: f64, unit: Option<crate::ast::DurationUnit>) -> String {
    use crate::ast::DurationUnit;
    // f64 Display already gives the canonical spelling: leading zero present,
    // no trailing zeros, integers without a fraction. The value is raw (50 for
    // `50ms`), so the unit suffix is just appended.
    let n = format!("{value}");
    match unit {
        Some(DurationUnit::Millis) => format!("{n}ms"),
        Some(DurationUnit::Seconds) => format!("{n}s"),
        None => n,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fmt(src: &str) -> String {
        format(src).expect("formats")
    }

    fn idempotent(src: &str) {
        let once = fmt(src);
        let twice = fmt(&once);
        assert_eq!(
            once, twice,
            "not idempotent:\n--once--\n{once}\n--twice--\n{twice}"
        );
    }

    #[test]
    fn canonical_spacing_and_blank_line() {
        let out = fmt("src lfo=lfo-1.out\nout=lfo*0.45+velocity*0.6");
        assert_eq!(
            out,
            "src lfo = lfo-1.out\n\nout = lfo * 0.45 + velocity * 0.6\n"
        );
    }

    #[test]
    fn minimal_parens() {
        // Required parens kept; single-atom parens already dropped by the parser.
        assert_eq!(fmt("out = (a + b) * c"), "out = (a + b) * c\n");
        assert_eq!(fmt("out = a * b + c"), "out = a * b + c\n");
        assert_eq!(fmt("out = (a) + b"), "out = a + b\n");
        assert_eq!(fmt("out = a - (b - c)"), "out = a - (b - c)\n");
    }

    #[test]
    fn power_and_unary() {
        assert_eq!(fmt("out = 2^3^2"), "out = 2 ^ 3 ^ 2\n");
        assert_eq!(fmt("out = (2^3)^2"), "out = (2 ^ 3) ^ 2\n");
        assert_eq!(fmt("out = -a^2"), "out = -a ^ 2\n");
        assert_eq!(fmt("out = -(a+b)"), "out = -(a + b)\n");
    }

    #[test]
    fn number_canonicalization() {
        assert_eq!(fmt("out = 0.50"), "out = 0.5\n");
        assert_eq!(fmt("out = 1.0"), "out = 1\n");
        assert_eq!(
            fmt("out = lag(velocity, 50ms)"),
            "out = lag(velocity, 50ms)\n"
        );
    }

    #[test]
    fn does_not_constant_fold() {
        // The formatter is not an optimizer (decision #7).
        assert_eq!(fmt("out = 1 + 2 * 3"), "out = 1 + 2 * 3\n");
    }

    #[test]
    fn ternary_and_calls() {
        assert_eq!(
            fmt("out = velocity>0.8?lfo:lfo*0.2"),
            "out = velocity > 0.8 ? lfo : lfo * 0.2\n"
        );
        assert_eq!(fmt("out = clamp(a,0,1)"), "out = clamp(a, 0, 1)\n");
    }

    #[test]
    fn address_without_instance() {
        assert_eq!(
            fmt("src o=osc.detune\nout=o"),
            "src o = osc.detune\n\nout = o\n"
        );
    }

    #[test]
    fn own_line_comment_leads_statement() {
        // A leading own-line comment is always followed by one blank line.
        let out = fmt("# header\nout = 1");
        assert_eq!(out, "# header\n\nout = 1\n");
    }

    #[test]
    fn comment_block_gets_exactly_one_blank_line() {
        // One or more own-line comments -> exactly one blank line before the
        // statement they document (no matter how many comment lines).
        let out = fmt("# line one\n# line two\nout = velocity");
        assert_eq!(out, "# line one\n# line two\n\nout = velocity\n");
    }

    #[test]
    fn trailing_comment_stays_on_line() {
        let out = fmt("out = velocity   #the velocity");
        assert_eq!(out, "out = velocity  # the velocity\n");
    }

    #[test]
    fn trailing_comment_does_not_force_blank_line() {
        // A comment on a code line stays on that line and does NOT insert a blank
        // before the next statement -- only own-line comment blocks do. (`let b`
        // follows `let a` with no blank; the blank before `out` is the separate
        // end-of-program rule, not the trailing comment.)
        let out = fmt("let a = 1 # first\nlet b = 2\nout = a + b");
        assert_eq!(out, "let a = 1  # first\nlet b = 2\n\nout = a + b\n");
    }

    #[test]
    fn out_set_off_by_blank_when_code_precedes() {
        // The final `out` gets a blank line before it when code precedes it, so
        // the end of the program is clear.
        assert_eq!(fmt("let d = 0.5\nout = d"), "let d = 0.5\n\nout = d\n");
    }

    #[test]
    fn out_alone_has_no_leading_blank() {
        // ... but only if there is code before it: a lone `out` is not.
        assert_eq!(fmt("out = velocity"), "out = velocity\n");
    }

    #[test]
    fn comment_canonicalizes_and_is_idempotent() {
        idempotent("#header\nsrc lfo=lfo-1.out\nout=lfo # trail");
    }

    #[test]
    fn idempotent_on_examples() {
        idempotent(
            "src lfo=lfo-1.out\nsrc env=env-2.out\nlet depth=lerp(0.2,1.0,velocity)\nout=clamp(env*depth+lfo*0.1,0,1)",
        );
        idempotent("out = velocity > 0.8 ? lfo : lfo * 0.2");
        idempotent("out = -a ^ 2 + (b - c) * d");
    }

    #[test]
    fn array_decl_and_index_format() {
        assert_eq!(
            fmt("arr seq=[0,0.5,1.0,-0.3]\nout=seq[floor(beat)%4]"),
            "arr seq = [0, 0.5, 1, -0.3]\n\nout = seq[floor(beat) % 4]\n"
        );
    }

    #[test]
    fn array_header_mixes_with_src() {
        // Header statements keep source order (here `arr` precedes `src`).
        assert_eq!(
            fmt("arr s=[1,2]\nsrc lfo=lfo-1.out\nout=lfo+s[0]"),
            "arr s = [1, 2]\nsrc lfo = lfo-1.out\n\nout = lfo + s[0]\n"
        );
    }

    #[test]
    fn array_format_is_idempotent() {
        idempotent("arr s = [0, 0.5, 1, -0.3]\nout = s[floor(beat) % len(s)]");
    }

    #[test]
    fn header_keeps_source_order_so_comments_stay_attached() {
        // `arr` before `src` in source must NOT be reordered, or the per-line
        // comment attachment would relocate these comments to the wrong owners.
        let out = fmt(
            "# arr doc\narr a = [1, 2]  # arr trail\n# src doc\nsrc lfo = lfo-1.out  # src trail\nout = lfo + a[0]",
        );
        assert_eq!(
            out,
            "# arr doc\n\narr a = [1, 2]  # arr trail\n# src doc\n\nsrc lfo = lfo-1.out  # src trail\n\nout = lfo + a[0]\n"
        );
    }

    #[test]
    fn parse_error_is_reported() {
        assert!(format("out = a < b < c").is_err());
        assert!(format("src lfo = lfo-1.out").is_err()); // missing out
    }

    #[test]
    fn state_decl_and_assignment_format() {
        // `state` is a header declaration (set off by a blank line); the
        // assignment renders without a keyword, like `out`.
        assert_eq!(
            fmt("state s=0\ns=s+velocity\nout=s"),
            "state s = 0\n\ns = s + velocity\n\nout = s\n"
        );
    }

    #[test]
    fn state_program_is_idempotent() {
        idempotent("state y = 0\nlet a = 0.2\ny = y + a * (velocity - y)\nout = y");
    }

    #[test]
    fn tanh_formats() {
        assert_eq!(fmt("out=tanh(velocity*4)"), "out = tanh(velocity * 4)\n");
    }

    #[test]
    fn multi_out_formats_and_round_trips() {
        // `out.left`/`out.right` render with their channel keyword; only the first
        // gets the leading blank line, so the stereo pair stays together.
        assert_eq!(
            fmt("let x=in_l*0.5\nout.left=x\nout.right=in_r"),
            "let x = in_l * 0.5\n\nout.left = x\nout.right = in_r\n"
        );
        idempotent("out.left = tanh(in_l)\nout.right = tanh(in_r)");
    }

    #[test]
    fn note_event_outputs_format_and_round_trip() {
        // The `note_event` field writes render with their `out.<field>` keyword
        // and format stably; the parser is dialect-agnostic so this is pure text.
        assert_eq!(
            fmt("out.pitch=note_pitch+12\nout.vel=note_vel*in1"),
            "out.pitch = note_pitch + 12\nout.vel = note_vel * in1\n"
        );
        idempotent("out.pitch = note_pitch + 12\nout.dur = note_dur\nout.gate = 1");
    }

    #[test]
    fn numbered_output_ports_format_and_round_trip() {
        // Control-ports `out1..out4` render bare (no dot), like every numbered
        // port; the formatter is dialect-agnostic so this is pure text.
        assert_eq!(
            fmt("out1=in1*in2\nout2=in3+in4"),
            "out1 = in1 * in2\nout2 = in3 + in4\n"
        );
        idempotent("out1 = in1\nout2 = in2\nout3 = in3\nout4 = in4");
    }

    #[test]
    fn param_declarations_render_and_round_trip() {
        // A `param` decl renders in the header with canonical spacing; the
        // optional `[min, max]` range and the label/tooltip strings round-trip.
        let out = fmt("param drive=0.5\nout1=in1*drive");
        assert!(out.contains("param drive = 0.5"), "got: {out}");
        let ranged = fmt("param cutoff=1000 [20,20000] \"Cutoff\" \"tip\"\nout1=cutoff");
        assert!(
            ranged.contains("param cutoff = 1000 [20, 20000] \"Cutoff\" \"tip\""),
            "got: {ranged}"
        );
        // Formatting the canonical output again is a no-op.
        assert_eq!(fmt(&ranged), ranged);
        assert_eq!(fmt(&out), out);
    }

    #[test]
    fn nested_ternary_preserves_meaning_and_round_trips() {
        use crate::compile::{CompileOptions, compile};
        use crate::eval::{EvalContext, RegisterFile};

        let cases = [
            "out = (1 ? 0 : 1) ? 2 : 3",
            "out = 1 ? 0 : (1 ? 2 : 3)",
            "out = 1 ? (0 ? 2 : 3) : 4",
            "out = ((0 ? 1 : 2) ? 0 : 1) ? 5 : 6",
        ];
        for src in cases {
            let formatted = fmt(src);
            assert_eq!(fmt(&formatted), formatted, "not idempotent: {formatted}");
            let (p1, d1) = compile(src, &CompileOptions::default());
            let (p2, d2) = compile(&formatted, &CompileOptions::default());
            assert!(d1.is_empty(), "{d1:?}");
            assert!(d2.is_empty(), "{d2:?}");
            let mut r1 = RegisterFile::new(0, 1);
            let mut r2 = RegisterFile::new(0, 1);
            let ctx = EvalContext::new(750.0);
            let v1 = p1.unwrap().script.eval(&[], &mut r1, &ctx);
            let v2 = p2.unwrap().script.eval(&[], &mut r2, &ctx);
            assert_eq!(
                v1.to_bits(),
                v2.to_bits(),
                "meaning changed: `{src}` -> `{formatted}` ({v1} vs {v2})"
            );
        }
        assert_eq!(
            fmt("out = (1 ? 0 : 1) ? 2 : 3"),
            "out = (1 ? 0 : 1) ? 2 : 3\n"
        );
    }

    #[test]
    fn non_associative_comparisons_keep_required_parens() {
        for src in [
            "out = (1 < 2) < 3",
            "out = (1 < 2) >= 0",
            "out = 1 < (2 < 3)",
            "out = (1 == 2) == 0",
            "out = (1 == 2) != 1",
            "out = 1 == (2 != 3)",
        ] {
            let formatted = fmt(src);
            let (_, diags) = parse(&formatted);
            assert!(
                !diags.iter().any(Diagnostic::is_error),
                "formatted `{formatted}` failed to reparse: {diags:?}"
            );
            assert_eq!(fmt(&formatted), formatted, "not idempotent: {formatted}");
        }
    }

    #[test]
    fn param_preserves_unit_strings_backslashes_hashes_and_ident_defaults() {
        // Known unit token preserved & canonicalized.
        let hz = fmt("param cutoff = 1000 [20, 20000] \"Cutoff\" unit hz\nout1 = cutoff");
        assert_eq!(
            hz,
            "param cutoff = 1000 [20, 20000] \"Cutoff\" unit hz\n\nout1 = cutoff\n"
        );
        assert_eq!(fmt(&hz), hz);

        // Unknown forward-compatible unit token preserved.
        let custom = fmt("param flux = 0.5 [0, 1] \"Flux\" unit fluxions\nout1 = flux");
        assert_eq!(
            custom,
            "param flux = 0.5 [0, 1] \"Flux\" unit fluxions\n\nout1 = flux\n"
        );
        assert_eq!(fmt(&custom), custom);

        // `#` inside string literal is not treated as a comment; real trailing comment survives.
        let hash = fmt("param osc = 1 [0, 2] \"Osc #1\"  # real comment\nout1 = osc");
        assert_eq!(
            hash,
            "param osc = 1 [0, 2] \"Osc #1\"  # real comment\n\nout1 = osc\n"
        );
        assert_eq!(fmt(&hash), hash);

        // Backslash in label stays literal and idempotent (no Rust Debug doubling).
        let slash = fmt("param mode = 0 [0, 1] \"A\\B\" \"L\\R\"\nout1 = mode");
        assert_eq!(
            slash,
            "param mode = 0 [0, 1] \"A\\B\" \"L\\R\"\n\nout1 = mode\n"
        );
        assert_eq!(fmt(&slash), slash);

        // Identifier default before `[min, max]` keeps parens so `[` is not parsed as index.
        for src in [
            "param phase = (pi) [0, tau]\nout1 = phase",
            "param phase = (-pi) [-tau, tau]\nout1 = phase",
            "param phase = (1 + pi) [0, tau]\nout1 = phase",
        ] {
            let formatted = fmt(src);
            let (prog, diags) = parse(&formatted);
            assert!(
                !diags.iter().any(Diagnostic::is_error),
                "reparse failed for `{formatted}`: {diags:?}"
            );
            assert!(prog.params[0].range.is_some(), "range lost: `{formatted}`");
            assert_eq!(fmt(&formatted), formatted);
        }
    }

    #[test]
    fn deep_unary_chain_round_trips_within_host_descent_limit() {
        let src = format!("out = {}1", "-".repeat(50));
        let formatted = fmt(&src);
        assert_eq!(formatted, format!("out = {}1\n", "-".repeat(50)));
        let (_, diags) = parse(&formatted);
        assert!(
            !diags.iter().any(Diagnostic::is_error),
            "formatted unary chain failed reparse: {diags:?}"
        );
        assert_eq!(fmt(&formatted), formatted);
    }
}
