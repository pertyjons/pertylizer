//! Recursive-descent parser: tokens → [`Program`].
//!
//! Follows the grammar documented in `docs/yams.md`. Key behaviours:
//! - **All errors collected** (decision #9): a malformed statement emits a
//!   diagnostic and recovers to the next separator, so later statements still
//!   parse. Lexer diagnostics are threaded in, so callers see one list.
//! - **Comparison operators are non-associative**: `a < b < c` and
//!   `a == b == c` are errors, not silent `(a < b) < c`.
//! - Operator precedence matches the grammar's ten-level ladder.

use crate::ast::{
    ArrayDecl, Assign, BinaryOp, Binding, BodyStmt, DelayDecl, DelayWrite, Expr, Ident, Local,
    ModuleRef, OutChannel, Output, ParamDecl, Program, StateDecl, UnaryOp,
};
use crate::diag::Diagnostic;
use crate::lexer::{Token, TokenKind, lex, lex_bounded_note};
use crate::parser_storage::{Bounded, Host, ParserStorage, PortableParserStorageQuote, Root};
use crate::portable_storage::PortableScriptStorageError;
use crate::span::Span;

/// Parse YAMS source into a [`Program`] plus all diagnostics (lexer + parser).
#[must_use]
pub fn parse(src: &str) -> (Program, Vec<Diagnostic>) {
    let (tokens, diags) = lex(src);
    match parse_tokens(tokens, diags, false, Host) {
        Ok(output) => output,
        Err(error) => match error {},
    }
}

/// Parse the portable Note profile with bounded AST storage. Syntax errors
/// stay in diagnostics; resource failures return Err without a partial Program.
pub fn parse_note_portable(
    src: &str,
) -> Result<(Program, Vec<Diagnostic>), PortableScriptStorageError> {
    let quote = PortableParserStorageQuote::for_source(src)?;
    let (tokens, diags) = lex_bounded_note(src)?;
    let (storage, diags) = Bounded::new(quote, diags)?;
    parse_tokens(tokens, diags, true, storage)
}
fn parse_tokens<S: ParserStorage>(
    tokens: Vec<Token>,
    diags: Vec<Diagnostic>,
    bounded: bool,
    storage: S,
) -> Result<(Program, Vec<Diagnostic>), S::Error> {
    let mut parser = Parser {
        tokens,
        pos: 0,
        diags,
        bounded,
        descent: 0,
        storage,
    };
    let program = parser.program();
    let diags = parser.storage.compact(parser.diags);
    parser.storage.finish()?;
    Ok((program, diags))
}
struct Parser<S: ParserStorage> {
    tokens: Vec<Token>,
    pos: usize,
    diags: Vec<Diagnostic>,
    bounded: bool,
    descent: usize,
    storage: S,
}

impl<S: ParserStorage> Parser<S> {
    // Bound recursive expression descent and constructed subtree depth in both
    // portable (descent 64, tree 32) and Host (descent 128, tree 64) modes so
    // adversarial inputs cannot overflow the call stack while valid 32-deep
    // Host expressions remain accepted by the parser.
    fn enter_expression(&mut self) -> bool {
        let limit = if self.bounded { 64 } else { MAX_HOST_DESCENT };
        if self.descent >= limit {
            let msg = if self.bounded {
                "native note parser descent exceeds 64"
            } else {
                "parser descent exceeds 128"
            };
            self.abort_bounded(msg);
            return false;
        }
        self.descent += 1;
        true
    }

    fn abort_bounded(&mut self, message: &'static str) {
        self.error_here(message);
        self.pos = self.tokens.len().saturating_sub(1);
    }

    fn bound_expression(&mut self, expr: Expr) -> Expr {
        let limit = if self.bounded {
            crate::bytecode::MAX_NESTING_DEPTH
        } else {
            MAX_HOST_TREE_DEPTH
        };
        if expression_exceeds_depth(&expr, 1, limit) {
            let msg = if self.bounded {
                "native note expression tree exceeds 32 levels"
            } else {
                "expression tree exceeds 64 levels"
            };
            self.abort_bounded(msg);
            return Expr::Error { span: expr.span() };
        }
        expr
    }

    // ---- cursor -----------------------------------------------------------

    fn cur_kind(&self) -> &TokenKind {
        if self.storage.failed() {
            return &TokenKind::Eof;
        }
        &self.tokens[self.pos].kind
    }

    fn peek_kind(&self, offset: usize) -> &TokenKind {
        if self.storage.failed() {
            return &TokenKind::Eof;
        }
        self.tokens
            .get(self.pos.saturating_add(offset))
            .map_or(&TokenKind::Eof, |t| &t.kind)
    }

    fn cur_span(&self) -> Span {
        self.tokens[self.pos].span
    }

    fn advance(&mut self) {
        if !self.is_eof() {
            self.pos += 1;
        }
    }

    fn is_eof(&self) -> bool {
        matches!(self.cur_kind(), TokenKind::Eof)
    }

    fn is(&self, kind: &TokenKind) -> bool {
        self.cur_kind() == kind
    }

    /// Consume the current token if it equals `kind` (unit variants only).
    fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.is(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn error(&mut self, span: Span, message: &'static str) {
        self.storage.diagnostic(&mut self.diags, span, message);
    }

    fn error_here(&mut self, message: &'static str) {
        let span = self.cur_span();
        self.error(span, message);
    }

    /// Skip tokens until a separator or EOF, then consume the separator. Used
    /// to resynchronize after a statement-level parse error.
    fn recover_to_sep(&mut self) {
        while !matches!(self.cur_kind(), TokenKind::Sep | TokenKind::Eof) {
            self.advance();
        }
        self.eat(&TokenKind::Sep);
    }

    fn skip_seps(&mut self) {
        while self.eat(&TokenKind::Sep) {}
    }

    /// Consume the statement terminator: a separator, or EOF (a missing final
    /// newline is tolerated). Anything else is an error + recovery.
    fn expect_terminator(&mut self) {
        match self.cur_kind() {
            TokenKind::Sep => self.advance(),
            TokenKind::Eof => {}
            _ => {
                self.error_here("expected end of statement");
                self.recover_to_sep();
            }
        }
    }

    fn eat_ident(&mut self) -> Option<Ident> {
        if matches!(self.cur_kind(), TokenKind::Ident(_)) {
            let id = Ident {
                name: self.copy_current_text(),
                span: self.cur_span(),
            };
            self.advance();
            Some(id)
        } else {
            None
        }
    }

    /// Like [`Self::eat_ident`] but also accepts keyword spellings (`out`,
    /// `src`, `let`) — used for member names so `lfo-1.out` works.
    fn eat_member(&mut self) -> Option<Ident> {
        if self.cur_kind().ident_text().is_some() {
            let id = Ident {
                name: self.copy_current_text(),
                span: self.cur_span(),
            };
            self.advance();
            Some(id)
        } else {
            None
        }
    }

    fn copy_current_text(&mut self) -> String {
        let kind = &self.tokens[self.pos].kind;
        let source = match kind {
            TokenKind::Str(value) => value.as_str(),
            _ => kind.ident_text().unwrap_or(""),
        };
        self.storage.text(source)
    }
    fn binary(&mut self, op: BinaryOp, lhs: Expr, rhs: Expr) -> Expr {
        let span = lhs.span().to(rhs.span());
        Expr::Binary {
            op,
            lhs: self.storage.child(lhs),
            rhs: self.storage.child(rhs),
            span,
        }
    }
    fn bound_binary(&mut self, op: BinaryOp, lhs: Expr, rhs: Expr) -> Expr {
        let expr = self.binary(op, lhs, rhs);
        self.bound_expression(expr)
    }
    // ---- program / statements --------------------------------------------

    fn program(&mut self) -> Program {
        self.skip_seps();
        let (bindings, arrays, states, params, delays) = self.parse_header();
        let (body, outputs) = self.parse_body();
        self.skip_seps();
        if !self.is_eof() {
            self.error_here("unexpected token after the 'out' statement");
            while !self.is_eof() {
                self.advance();
            }
        }
        Program {
            bindings,
            arrays,
            states,
            params,
            delays,
            body,
            outputs,
        }
    }

    /// Parse the header section: `src` bindings, `arr` const-table declarations,
    /// `state` cell declarations, `param` knob declarations, and `delay` line
    /// declarations, in any order, until the body (`let` / assignment / `out`) begins.
    #[allow(clippy::type_complexity)]
    fn parse_header(
        &mut self,
    ) -> (
        Vec<Binding>,
        Vec<ArrayDecl>,
        Vec<StateDecl>,
        Vec<ParamDecl>,
        Vec<DelayDecl>,
    ) {
        let mut bindings = self.storage.root(Root::Bindings);
        let mut arrays = self.storage.root(Root::Arrays);
        let mut states = self.storage.root(Root::States);
        let mut params = self.storage.root(Root::Params);
        let mut delays = self.storage.root(Root::Delays);
        loop {
            match self.cur_kind() {
                TokenKind::Src => match self.parse_binding() {
                    Some(b) => self.storage.push_root(&mut bindings, b),
                    None => self.recover_to_sep(),
                },
                TokenKind::Arr => match self.parse_array_decl() {
                    Some(a) => self.storage.push_root(&mut arrays, a),
                    None => self.recover_to_sep(),
                },
                TokenKind::State => match self.parse_state_decl() {
                    Some(s) => self.storage.push_root(&mut states, s),
                    None => self.recover_to_sep(),
                },
                TokenKind::Param => match self.parse_param_decl() {
                    Some(p) => self.storage.push_root(&mut params, p),
                    None => self.recover_to_sep(),
                },
                TokenKind::Ident(name)
                    if name == "delay" && matches!(self.peek_kind(1), TokenKind::Ident(_)) =>
                {
                    match self.parse_delay_decl() {
                        Some(d) => self.storage.push_root(&mut delays, d),
                        None => self.recover_to_sep(),
                    }
                }
                _ => break,
            }
        }
        (bindings, arrays, states, params, delays)
    }

    /// `delay <name>[<len>]` — declare a bounded audio-rate delay line.
    fn parse_delay_decl(&mut self) -> Option<DelayDecl> {
        let start = self.cur_span();
        self.advance(); // `delay`
        let Some(name) = self.eat_ident() else {
            self.error_here("expected a name after 'delay'");
            return None;
        };
        if !self.eat(&TokenKind::LBracket) {
            self.error_here("expected '[' after delay line name");
            return None;
        }
        let len = self.expr();
        let end = self.cur_span();
        if !self.eat(&TokenKind::RBracket) {
            self.error_here("expected ']' after delay length");
            return None;
        }
        let span = start.to(end);
        self.expect_terminator();
        Some(DelayDecl { name, len, span })
    }

    /// `param <name> = <default> [ '[' <min> ',' <max> ']' ] [ <str> [ <str> ] ]`
    /// — a user-facing knob declaration (dialect-checked by the compiler).
    fn parse_param_decl(&mut self) -> Option<ParamDecl> {
        let start = self.cur_span();
        self.advance(); // `param`
        let Some(name) = self.eat_ident() else {
            self.error_here("expected a name after 'param'");
            return None;
        };
        if !self.eat(&TokenKind::Eq) {
            self.error_here("expected '=' in param declaration");
            return None;
        }
        let default = self.expr();
        // Optional `[min, max]` range.
        let range = if self.eat(&TokenKind::LBracket) {
            let min = self.expr();
            if !self.eat(&TokenKind::Comma) {
                self.error_here("expected ',' between the param's min and max");
                return None;
            }
            let max = self.expr();
            if !self.eat(&TokenKind::RBracket) {
                self.error_here("expected ']' to close the param range");
                return None;
            }
            Some((min, max))
        } else {
            None
        };
        // Optional positional strings: label first, then tooltip.
        let label = self.eat_str();
        let tooltip = if label.is_some() {
            self.eat_str()
        } else {
            None
        };
        // Optional `unit <token>` clause (e.g. `unit hz`) — a bare `unit`
        // identifier followed by a unit token. An unrecognized token maps to
        // `None`, so scripts stay forward-compatible.
        let unit = if matches!(self.cur_kind(), TokenKind::Ident(n) if n == "unit") {
            self.advance(); // `unit`
            match self.eat_ident() {
                Some(tok) => crate::unit::ParameterUnit::from_token(&tok.name),
                None => {
                    self.error_here("expected a unit token after 'unit' (e.g. hz, db, ms)");
                    crate::unit::ParameterUnit::None
                }
            }
        } else {
            crate::unit::ParameterUnit::None
        };
        let span = start.to(self.cur_span());
        self.expect_terminator();
        Some(ParamDecl {
            name,
            default,
            range,
            label,
            tooltip,
            unit,
            span,
        })
    }

    /// Consume a string-literal token, returning its content (or `None` if the
    /// current token is not a string). Used for the optional `param` label/tooltip.
    fn eat_str(&mut self) -> Option<String> {
        if matches!(self.cur_kind(), TokenKind::Str(_)) {
            let s = self.copy_current_text();
            self.advance();
            Some(s)
        } else {
            None
        }
    }

    /// `state <name> = <expr>` — declare a persistent state cell.
    fn parse_state_decl(&mut self) -> Option<StateDecl> {
        let start = self.cur_span();
        self.advance(); // `state`
        let Some(name) = self.eat_ident() else {
            self.error_here("expected a name after 'state'");
            return None;
        };
        if !self.eat(&TokenKind::Eq) {
            self.error_here("expected '=' in state declaration");
            return None;
        }
        let init = self.expr();
        let span = start.to(init.span());
        self.expect_terminator();
        Some(StateDecl { name, init, span })
    }

    fn parse_array_decl(&mut self) -> Option<ArrayDecl> {
        let start = self.cur_span();
        self.advance(); // `arr`
        let Some(name) = self.eat_ident() else {
            self.error_here("expected an array name after 'arr'");
            return None;
        };
        if !self.eat(&TokenKind::Eq) {
            self.error_here("expected '=' in arr declaration");
            return None;
        }
        if !self.eat(&TokenKind::LBracket) {
            self.error_here("expected '[' to begin the array elements");
            return None;
        }
        let mut elements = Vec::new();
        if !self.is(&TokenKind::RBracket) {
            loop {
                let expr = self.expr();
                self.storage.push_list(&mut elements, expr);
                if self.eat(&TokenKind::Comma) {
                    continue;
                }
                break;
            }
        }
        let end = self.cur_span();
        if !self.eat(&TokenKind::RBracket) {
            self.error_here("expected ',' or ']' in array elements");
            return None;
        }
        let span = start.to(end);
        self.expect_terminator();
        Some(ArrayDecl {
            name,
            elements,
            span,
        })
    }

    fn parse_binding(&mut self) -> Option<Binding> {
        let start = self.cur_span();
        self.advance(); // `src`
        let Some(alias) = self.eat_ident() else {
            self.error_here("expected an alias name after 'src'");
            return None;
        };
        if !self.eat(&TokenKind::Eq) {
            self.error_here("expected '=' in src binding");
            return None;
        }
        let address = self.parse_address()?;
        let span = start.to(address.span);
        self.expect_terminator();
        Some(Binding {
            alias,
            address,
            span,
        })
    }

    fn parse_address(&mut self) -> Option<ModuleRef> {
        let Some(module) = self.eat_ident() else {
            self.error_here("expected a module name");
            return None;
        };
        let mut instance = None;
        if self.eat(&TokenKind::Minus) {
            match self.cur_kind() {
                TokenKind::Number {
                    value,
                    is_int: true,
                    ..
                } => {
                    // Checked `u32` conversion: every `u32` (0..=4_294_967_295)
                    // is exact in `f64`, and `4_294_967_296.0` is also exact, so
                    // any integer >= 2^32 parses >= 4_294_967_296.0 (or +inf).
                    let raw = *value;
                    if raw.is_finite()
                        && raw >= 0.0
                        && raw <= f64::from(u32::MAX)
                        && raw.fract() == 0.0
                    {
                        instance = Some(raw as u32);
                        self.advance();
                    } else {
                        self.error_here("module instance number is out of range");
                        return None;
                    }
                }
                _ => {
                    self.error_here("expected an integer instance number after '-'");
                    return None;
                }
            }
        }
        if !self.eat(&TokenKind::Dot) {
            self.error_here("expected '.' before the member name");
            return None;
        }
        let Some(member) = self.eat_member() else {
            self.error_here("expected a member (port or param) name");
            return None;
        };
        let span = module.span.to(member.span);
        Some(ModuleRef {
            module: module.name,
            instance,
            member: member.name,
            span,
        })
    }

    /// Parse the body: an ordered sequence of `let` locals and `<name> = expr`
    /// state assignments, terminated by one or more `out` statements (a single
    /// mono `out`, or `out.left` / `out.right`). Order is preserved (it matters
    /// for state).
    fn parse_body(&mut self) -> (Vec<BodyStmt>, Vec<Output>) {
        let mut body = self.storage.root(Root::Body);
        // Phase 1: body statements (`let` locals, `s = expr` state assigns), up to
        // the first output. A numbered-output identifier (`out1..out4`) ends the
        // body just like the `out` keyword does — both are handled by the output
        // loop below, so outputs always form one contiguous trailing block.
        loop {
            match self.cur_kind() {
                TokenKind::Let => match self.parse_local() {
                    Some(l) => self.storage.push_root(&mut body, BodyStmt::Local(l)),
                    None => self.recover_to_sep(),
                },
                // `delay_write(<name>, <expr>)` statement.
                TokenKind::Ident(name)
                    if name == "delay_write" && matches!(self.peek_kind(1), TokenKind::LParen) =>
                {
                    match self.parse_delay_write() {
                        Some(w) => self.storage.push_root(&mut body, BodyStmt::DelayWrite(w)),
                        None => self.recover_to_sep(),
                    }
                }
                // A bare identifier is either a `state` assignment (`s = expr`) or
                // a numbered CV output; the latter ends the body block.
                TokenKind::Ident(_) if self.peek_numbered_output().is_none() => {
                    match self.parse_assign() {
                        Some(a) => self.storage.push_root(&mut body, BodyStmt::Assign(a)),
                        None => self.recover_to_sep(),
                    }
                }
                _ => break,
            }
        }
        // Phase 2: the trailing output block — keyword outputs (`out`, `out.left`,
        // `out.pitch`, …) and numbered CV outputs (`out1..out4 = expr`, the
        // control-ports Script module), interleaved in any order. Numbered outputs
        // route here regardless of dialect; the compiler rejects them outside the
        // control-ports dialect (like `out.left` outside audio-rate).
        let mut outputs = self.storage.root(Root::Outputs);
        loop {
            match self.cur_kind() {
                TokenKind::Out => match self.parse_output() {
                    Some(o) => self.storage.push_root(&mut outputs, o),
                    None => self.recover_to_sep(),
                },
                TokenKind::Ident(_) => match self.peek_numbered_output() {
                    Some(Ok(slot)) => match self.parse_numbered_output(OutChannel::Out(slot)) {
                        Some(o) => self.storage.push_root(&mut outputs, o),
                        None => self.recover_to_sep(),
                    },
                    Some(Err(())) => {
                        self.error_here("only out1..out4 are available (max 4 CV outputs)");
                        self.recover_to_sep();
                    }
                    // An ordinary identifier here is a stray statement after the
                    // output block; stop and let the caller flag the leftover.
                    None => break,
                },
                _ => break,
            }
        }
        if outputs.is_empty() {
            self.error_here("expected 'out = …'");
        }
        (body, outputs)
    }

    /// Classify the current identifier token as a numbered CV output port, if it
    /// spells one (`out1..out4` → `Ok(slot)`, any other all-digit `out<N>` →
    /// `Err`, an ordinary identifier → `None`). Borrows only inside this method so
    /// the caller can dispatch to a `&mut self` parse without a borrow conflict.
    fn peek_numbered_output(&self) -> Option<Result<u8, ()>> {
        if let TokenKind::Ident(name) = self.cur_kind() {
            crate::symbols::output_port_index(name)
        } else {
            None
        }
    }

    /// `out<N> = <expr>` — a numbered CV output statement (control-ports Script
    /// module). The current token is the `out<N>` identifier; `channel` is its
    /// already-resolved [`OutChannel::Out`] slot.
    fn parse_numbered_output(&mut self, channel: OutChannel) -> Option<Output> {
        let start = self.cur_span();
        self.advance(); // the `out<N>` identifier
        if !self.eat(&TokenKind::Eq) {
            self.error_here("expected '=' after output port name");
            return None;
        }
        let expr = self.expr();
        let span = start.to(expr.span());
        self.expect_terminator();
        Some(Output {
            channel,
            expr,
            span,
        })
    }

    /// `delay_write(<name>, <expr>)` — write one sample into a declared delay line.
    fn parse_delay_write(&mut self) -> Option<DelayWrite> {
        let start = self.cur_span();
        self.advance(); // `delay_write`
        if !self.eat(&TokenKind::LParen) {
            self.error_here("expected '(' after 'delay_write'");
            return None;
        }
        let Some(name) = self.eat_ident() else {
            self.error_here("expected a delay line name as the first argument to 'delay_write'");
            return None;
        };
        if !self.eat(&TokenKind::Comma) {
            self.error_here("expected ',' after delay line name in 'delay_write'");
            return None;
        }
        let expr = self.expr();
        let end = self.cur_span();
        if !self.eat(&TokenKind::RParen) {
            self.error_here("expected ')' to close 'delay_write'");
            return None;
        }
        let span = start.to(end);
        self.expect_terminator();
        Some(DelayWrite { name, expr, span })
    }

    /// `<name> = <expr>` — a state-cell assignment statement.
    fn parse_assign(&mut self) -> Option<Assign> {
        let Some(name) = self.eat_ident() else {
            self.error_here("expected a name");
            return None;
        };
        if !self.eat(&TokenKind::Eq) {
            self.error_here("expected '=' (a bare statement must be a `state` assignment)");
            return None;
        }
        let expr = self.expr();
        let span = name.span.to(expr.span());
        self.expect_terminator();
        Some(Assign { name, expr, span })
    }

    fn parse_local(&mut self) -> Option<Local> {
        let start = self.cur_span();
        self.advance(); // `let`
        let Some(name) = self.eat_ident() else {
            self.error_here("expected a name after 'let'");
            return None;
        };
        if !self.eat(&TokenKind::Eq) {
            self.error_here("expected '=' in let binding");
            return None;
        }
        let expr = self.expr();
        let span = start.to(expr.span());
        self.expect_terminator();
        Some(Local { name, expr, span })
    }

    fn parse_output(&mut self) -> Option<Output> {
        let start = self.cur_span();
        self.advance(); // `out`
        // Optional member selector after `out.`: the stereo multi-out
        // (`left`/`right`, audio-rate) or a note-event field
        // (`pitch`/`vel`/`dur`/`gate`, `note_event`). A bare `out` is mono. The
        // parser is dialect-agnostic; the compiler rejects members that do not
        // belong to the active dialect.
        let channel = if self.eat(&TokenKind::Dot) {
            match self.eat_member() {
                Some(id) if id.name == "left" => OutChannel::Left,
                Some(id) if id.name == "right" => OutChannel::Right,
                Some(id) if id.name == "pitch" => OutChannel::Pitch,
                Some(id) if id.name == "vel" => OutChannel::Vel,
                Some(id) if id.name == "dur" => OutChannel::Dur,
                Some(id) if id.name == "gate" => OutChannel::Gate,
                Some(id) => {
                    self.error(
                        id.span,
                        "expected `left`, `right`, `pitch`, `vel`, `dur`, or `gate` after `out.`",
                    );
                    OutChannel::Mono
                }
                None => {
                    self.error_here("expected a channel or field name after `out.`");
                    return None;
                }
            }
        } else {
            OutChannel::Mono
        };
        if !self.eat(&TokenKind::Eq) {
            self.error_here("expected '=' in 'out' statement");
            return None;
        }
        let expr = self.expr();
        let span = start.to(expr.span());
        // Outputs need a terminator now that several may follow one another.
        self.expect_terminator();
        Some(Output {
            channel,
            expr,
            span,
        })
    }

    // ---- expressions ------------------------------------------------------

    fn expr(&mut self) -> Expr {
        self.ternary()
    }

    fn ternary(&mut self) -> Expr {
        if !self.enter_expression() {
            return Expr::Error {
                span: self.cur_span(),
            };
        }
        let cond = self.logic_or();
        let expr = if self.eat(&TokenKind::Question) {
            let then = self.expr();
            if !self.eat(&TokenKind::Colon) {
                self.error_here("expected ':' in ternary");
            }
            let els = self.ternary();
            let span = cond.span().to(els.span());
            Expr::Ternary {
                cond: self.storage.child(cond),
                then: self.storage.child(then),
                els: self.storage.child(els),
                span,
            }
        } else {
            cond
        };
        self.descent -= 1;
        self.bound_expression(expr)
    }

    fn logic_or(&mut self) -> Expr {
        let mut lhs = self.logic_and();
        while self.eat(&TokenKind::OrOr) {
            let rhs = self.logic_and();
            lhs = self.bound_binary(BinaryOp::Or, lhs, rhs);
        }
        lhs
    }

    fn logic_and(&mut self) -> Expr {
        let mut lhs = self.equality();
        while self.eat(&TokenKind::AndAnd) {
            let rhs = self.equality();
            lhs = self.bound_binary(BinaryOp::And, lhs, rhs);
        }
        lhs
    }

    fn equality(&mut self) -> Expr {
        let lhs = self.relational();
        let op = match self.cur_kind() {
            TokenKind::EqEq => Some(BinaryOp::Eq),
            TokenKind::BangEq => Some(BinaryOp::Ne),
            _ => None,
        };
        let Some(op) = op else { return lhs };
        self.advance();
        let rhs = self.relational();
        let node = self.bound_binary(op, lhs, rhs);
        if matches!(self.cur_kind(), TokenKind::EqEq | TokenKind::BangEq) {
            self.chained_comparison_error(|k| matches!(k, TokenKind::EqEq | TokenKind::BangEq));
        }
        node
    }

    fn relational(&mut self) -> Expr {
        let lhs = self.additive();
        let op = match self.cur_kind() {
            TokenKind::Lt => Some(BinaryOp::Lt),
            TokenKind::Gt => Some(BinaryOp::Gt),
            TokenKind::Le => Some(BinaryOp::Le),
            TokenKind::Ge => Some(BinaryOp::Ge),
            _ => None,
        };
        let Some(op) = op else { return lhs };
        self.advance();
        let rhs = self.additive();
        let node = self.bound_binary(op, lhs, rhs);
        if is_relational(self.cur_kind()) {
            self.chained_comparison_error(is_relational);
        }
        node
    }

    /// Report a non-associative comparison chain and consume the rest of the
    /// chain (so the remaining operands are not re-reported as stray tokens).
    fn chained_comparison_error(&mut self, is_op: fn(&TokenKind) -> bool) {
        self.error_here("comparison operators cannot be chained; parenthesize");
        while is_op(self.cur_kind()) {
            self.advance();
            // Discard the extra operand to keep recovering.
            let _ = self.additive();
        }
    }

    fn additive(&mut self) -> Expr {
        let mut lhs = self.multiplicative();
        loop {
            let op = match self.cur_kind() {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Sub,
                _ => break,
            };
            self.advance();
            let rhs = self.multiplicative();
            lhs = self.bound_binary(op, lhs, rhs);
        }
        lhs
    }

    fn multiplicative(&mut self) -> Expr {
        let mut lhs = self.unary();
        loop {
            let op = match self.cur_kind() {
                TokenKind::Star => BinaryOp::Mul,
                TokenKind::Slash => BinaryOp::Div,
                TokenKind::Percent => BinaryOp::Rem,
                _ => break,
            };
            self.advance();
            let rhs = self.unary();
            lhs = self.bound_binary(op, lhs, rhs);
        }
        lhs
    }

    fn unary(&mut self) -> Expr {
        if !self.enter_expression() {
            return Expr::Error {
                span: self.cur_span(),
            };
        }
        let op = match self.cur_kind() {
            TokenKind::Minus => Some(UnaryOp::Neg),
            TokenKind::Bang => Some(UnaryOp::Not),
            _ => None,
        };
        let expr = if let Some(op) = op {
            let start = self.cur_span();
            self.advance();
            let rhs = self.unary();
            let span = start.to(rhs.span());
            Expr::Unary {
                op,
                rhs: self.storage.child(rhs),
                span,
            }
        } else {
            self.power()
        };
        self.descent -= 1;
        self.bound_expression(expr)
    }

    fn power(&mut self) -> Expr {
        let base = self.primary();
        if self.eat(&TokenKind::Caret) {
            // Right-associative: the exponent is a full `unary`.
            let exp = self.unary();
            return self.bound_binary(BinaryOp::Pow, base, exp);
        }
        base
    }

    fn primary(&mut self) -> Expr {
        let span = self.cur_span();
        match self.cur_kind() {
            TokenKind::Number { value, unit, .. } => {
                let (value, unit) = (*value, *unit);
                self.advance();
                Expr::Number { value, unit, span }
            }
            TokenKind::Ident(_) => {
                let name = self.copy_current_text();
                self.advance();
                if self.eat(&TokenKind::LParen) {
                    let (args, end) = self.parse_args();
                    Expr::Call {
                        name,
                        args,
                        span: span.to(end),
                    }
                } else if self.eat(&TokenKind::LBracket) {
                    let index = self.expr();
                    let end = self.cur_span();
                    if !self.eat(&TokenKind::RBracket) {
                        self.error_here("expected ']' to close the index");
                    }
                    Expr::Index {
                        name,
                        index: self.storage.child(index),
                        span: span.to(end),
                    }
                } else {
                    Expr::Var { name, span }
                }
            }
            TokenKind::LParen => {
                self.advance();
                let inner = self.expr();
                if !self.eat(&TokenKind::RParen) {
                    self.error_here("expected ')'");
                }
                // Grouping is structural in the tree; return the inner node.
                inner
            }
            _ => {
                self.error_here("expected an expression");
                Expr::Error { span }
            }
        }
    }

    /// Parse a `(`-opened argument list up to and including `)`. Returns the
    /// args and the span of the closing token (or the error site).
    fn parse_args(&mut self) -> (Vec<Expr>, Span) {
        let mut args = Vec::new();
        if !self.is(&TokenKind::RParen) {
            loop {
                let expr = self.expr();
                self.storage.push_list(&mut args, expr);
                if self.eat(&TokenKind::Comma) {
                    continue;
                }
                break;
            }
        }
        let end = self.cur_span();
        if !self.eat(&TokenKind::RParen) {
            self.error_here("expected ',' or ')' in argument list");
        }
        (args, end)
    }
}

const MAX_HOST_DESCENT: usize = 128;
const MAX_HOST_TREE_DEPTH: usize = 64;

fn expression_exceeds_depth(expr: &Expr, depth: usize, limit: usize) -> bool {
    if depth > limit {
        return true;
    }
    match expr {
        Expr::Unary { rhs, .. } | Expr::Index { index: rhs, .. } => {
            expression_exceeds_depth(rhs, depth + 1, limit)
        }
        Expr::Binary { lhs, rhs, .. } => {
            expression_exceeds_depth(rhs, depth + 1, limit)
                || expression_exceeds_depth(lhs, depth + 1, limit)
        }
        Expr::Ternary {
            cond, then, els, ..
        } => {
            expression_exceeds_depth(els, depth + 1, limit)
                || expression_exceeds_depth(then, depth + 1, limit)
                || expression_exceeds_depth(cond, depth + 1, limit)
        }
        Expr::Call { args, .. } => args
            .iter()
            .rev()
            .any(|arg| expression_exceeds_depth(arg, depth + 1, limit)),
        Expr::Number { .. } | Expr::Var { .. } | Expr::Error { .. } => false,
    }
}

fn is_relational(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Lt | TokenKind::Gt | TokenKind::Le | TokenKind::Ge
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::Expr;

    fn parse_ok(src: &str) -> Program {
        let (program, diags) = parse(src);
        let errors: Vec<_> = diags.iter().filter(|d| d.is_error()).collect();
        assert!(errors.is_empty(), "unexpected errors: {errors:?}");
        program
    }

    fn errors(src: &str) -> Vec<String> {
        let (_program, diags) = parse(src);
        diags
            .into_iter()
            .filter(|d| d.is_error())
            .map(|d| d.message)
            .collect()
    }

    fn out_expr(program: &Program) -> &Expr {
        &program.outputs.first().expect("an output").expr
    }

    #[test]
    fn binding_with_instance() {
        let p = parse_ok("src lfo = lfo-1.out\nout = lfo");
        assert_eq!(p.bindings.len(), 1);
        let b = &p.bindings[0];
        assert_eq!(b.alias.name, "lfo");
        assert_eq!(b.address.module, "lfo");
        assert_eq!(b.address.instance, Some(1));
        assert_eq!(b.address.member, "out");
    }

    #[test]
    fn binding_without_instance_defaults_later() {
        let p = parse_ok("src o = osc.detune\nout = o");
        assert_eq!(p.bindings[0].address.instance, None);
        assert_eq!(p.bindings[0].address.member, "detune");
    }

    #[test]
    fn locals_and_output() {
        let p = parse_ok("let depth = 0.5\nout = depth");
        assert_eq!(p.body.len(), 1);
        let BodyStmt::Local(l) = &p.body[0] else {
            panic!("expected a local");
        };
        assert_eq!(l.name.name, "depth");
        assert!(matches!(out_expr(&p), Expr::Var { .. }));
    }

    #[test]
    fn state_decl_and_assignment_parse() {
        // `state` is a header declaration; `s = expr` is an ordered body statement.
        let p = parse_ok("state s = 0\nlet x = s + 1\ns = x\nout = s");
        assert_eq!(p.states.len(), 1);
        assert_eq!(p.states[0].name.name, "s");
        assert_eq!(p.body.len(), 2);
        assert!(matches!(p.body[0], BodyStmt::Local(_)));
        let BodyStmt::Assign(a) = &p.body[1] else {
            panic!("expected an assignment");
        };
        assert_eq!(a.name.name, "s");
    }

    #[test]
    fn precedence_mul_binds_tighter_than_add() {
        // 1 + 2 * 3 → Add(1, Mul(2, 3))
        let p = parse_ok("out = 1 + 2 * 3");
        let Expr::Binary { op, rhs, .. } = out_expr(&p) else {
            panic!("expected binary");
        };
        assert_eq!(*op, BinaryOp::Add);
        assert!(matches!(
            **rhs,
            Expr::Binary {
                op: BinaryOp::Mul,
                ..
            }
        ));
    }

    #[test]
    fn power_is_right_associative() {
        // 2 ^ 3 ^ 2 → Pow(2, Pow(3, 2))
        let p = parse_ok("out = 2 ^ 3 ^ 2");
        let Expr::Binary { op, rhs, .. } = out_expr(&p) else {
            panic!("expected binary");
        };
        assert_eq!(*op, BinaryOp::Pow);
        assert!(matches!(
            **rhs,
            Expr::Binary {
                op: BinaryOp::Pow,
                ..
            }
        ));
    }

    #[test]
    fn unary_neg_binds_looser_than_power() {
        // -a ^ 2 → Neg(Pow(a, 2))
        let p = parse_ok("out = -a ^ 2");
        let Expr::Unary { op, rhs, .. } = out_expr(&p) else {
            panic!("expected unary");
        };
        assert_eq!(*op, UnaryOp::Neg);
        assert!(matches!(
            **rhs,
            Expr::Binary {
                op: BinaryOp::Pow,
                ..
            }
        ));
    }

    #[test]
    fn ternary_is_right_associative() {
        // a ? b : c ? d : e → a ? b : (c ? d : e)
        let p = parse_ok("out = a ? b : c ? d : e");
        let Expr::Ternary { els, .. } = out_expr(&p) else {
            panic!("expected ternary");
        };
        assert!(matches!(**els, Expr::Ternary { .. }));
    }

    #[test]
    fn call_with_args() {
        let p = parse_ok("out = clamp(a, 0, 1)");
        let Expr::Call { name, args, .. } = out_expr(&p) else {
            panic!("expected call");
        };
        assert_eq!(name, "clamp");
        assert_eq!(args.len(), 3);
    }

    #[test]
    fn mixed_comparison_levels_allowed() {
        // a < b == c → (a < b) == c — different levels, not chaining.
        let p = parse_ok("out = a < b == c");
        let Expr::Binary { op, lhs, .. } = out_expr(&p) else {
            panic!("expected binary");
        };
        assert_eq!(*op, BinaryOp::Eq);
        assert!(matches!(
            **lhs,
            Expr::Binary {
                op: BinaryOp::Lt,
                ..
            }
        ));
    }

    #[test]
    fn chained_relational_is_an_error() {
        let errs = errors("out = a < b < c");
        assert!(
            errs.iter().any(|e| e.contains("cannot be chained")),
            "got: {errs:?}"
        );
    }

    #[test]
    fn chained_equality_is_an_error() {
        let errs = errors("out = a == b == c");
        assert!(
            errs.iter().any(|e| e.contains("cannot be chained")),
            "got: {errs:?}"
        );
    }

    #[test]
    fn multi_out_channels_parse() {
        // `out.left` / `out.right` parse into channel-tagged Output statements.
        let p = parse_ok("out.left = a\nout.right = b");
        assert_eq!(p.outputs.len(), 2);
        assert_eq!(p.outputs[0].channel, OutChannel::Left);
        assert_eq!(p.outputs[1].channel, OutChannel::Right);
        // A bare `out` is mono.
        let m = parse_ok("out = a");
        assert_eq!(m.outputs[0].channel, OutChannel::Mono);
    }

    #[test]
    fn bad_output_forms_are_errors() {
        // A bare identifier after `out` (no dot) is not a channel — it's a syntax
        // error (the old "named output" form is gone).
        assert!(!errors("out foo = 1").is_empty());
        // An unknown member after the dot is rejected.
        assert!(
            errors("out.middle = 1")
                .iter()
                .any(|e| e.contains("`left`, `right`, `pitch`"))
        );
    }

    #[test]
    fn missing_output_is_an_error() {
        let errs = errors("src lfo = lfo-1.out");
        assert!(errs.iter().any(|e| e.contains("out")), "got: {errs:?}");
    }

    #[test]
    fn non_integer_instance_is_an_error() {
        let errs = errors("src x = lfo-1.5\nout = x");
        assert!(
            errs.iter().any(|e| e.contains("integer instance")),
            "got: {errs:?}"
        );
    }

    #[test]
    fn recovers_after_a_bad_binding() {
        // First binding is malformed (no '='); the second + output still parse.
        let (program, diags) = parse("src a lfo-1.out\nsrc b = osc.out\nout = b");
        assert!(diags.iter().any(Diagnostic::is_error));
        assert_eq!(program.bindings.len(), 1);
        assert_eq!(program.bindings[0].alias.name, "b");
        assert!(!program.outputs.is_empty());
    }

    #[test]
    fn array_decl_parses() {
        let p = parse_ok("arr seq = [0, 0.5, 1, -0.3]\nout = seq[0]");
        assert_eq!(p.arrays.len(), 1);
        assert_eq!(p.arrays[0].name.name, "seq");
        assert_eq!(p.arrays[0].elements.len(), 4);
        let Expr::Index { name, .. } = out_expr(&p) else {
            panic!("expected index");
        };
        assert_eq!(name, "seq");
    }

    #[test]
    fn empty_array_decl_parses() {
        // Emptiness is a compile-time error, not a parse error.
        let p = parse_ok("arr e = []\nout = 0");
        assert!(p.arrays[0].elements.is_empty());
    }

    #[test]
    fn index_with_complex_expression() {
        let p = parse_ok("arr s = [1, 2]\nout = s[floor(beat) % 2]");
        let Expr::Index { name, index, .. } = out_expr(&p) else {
            panic!("expected index");
        };
        assert_eq!(name, "s");
        assert!(matches!(
            **index,
            Expr::Binary {
                op: BinaryOp::Rem,
                ..
            }
        ));
    }

    #[test]
    fn header_mixes_src_and_arr() {
        let p = parse_ok("src lfo = lfo-1.out\narr s = [1, 2]\nout = lfo + s[0]");
        assert_eq!(p.bindings.len(), 1);
        assert_eq!(p.arrays.len(), 1);
    }

    #[test]
    fn unterminated_array_is_an_error() {
        let errs = errors("arr s = [1, 2\nout = 0");
        assert!(!errs.is_empty(), "got: {errs:?}");
    }

    #[test]
    fn worked_example_full_program() {
        let p = parse_ok(
            "src lfo = lfo-1.out\nsrc env = env-2.out\nlet depth = lerp(0.2, 1.0, velocity)\nout = clamp(env * depth + lfo * 0.1, 0, 1)",
        );
        assert_eq!(p.bindings.len(), 2);
        assert_eq!(p.body.len(), 1);
        assert!(matches!(out_expr(&p), Expr::Call { .. }));
    }
}

#[cfg(test)]
#[path = "parser_original.rs"]
mod original;
#[cfg(test)]
#[path = "parser_storage_tests.rs"]
mod storage_tests;
