//! Synchronous, non-real-time YAMS completion for incomplete editor buffers.
//! Parse only completed statements for scope. Use tokens for the unfinished
//! statement so a missing expression or closing delimiter needs no repair.

use crate::ast::{BodyStmt, OutChannel, Program};
use crate::lexer::{Token, TokenKind as K, lex};
use crate::symbols::{CONTEXT_CATALOG, FUNCTION_CATALOG, FnKind, MACRO_CATALOG, Stateful};
use crate::{MAX_SOURCE_LEN, Span, parse};
use std::num::NonZeroU32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    ModMatrix,
    Control,
    Audio,
    Note,
    NoteWithParams,
}

impl Dialect {
    fn is_note(self) -> bool {
        matches!(self, Self::Note | Self::NoteWithParams)
    }

    fn has_params(self) -> bool {
        matches!(self, Self::Control | Self::Audio | Self::NoteWithParams)
    }
}

/// A UTF-8 byte position tied to the buffer it was checked against.
#[must_use]
#[derive(Debug, Clone, Copy)]
pub struct Cursor<'a> {
    source: &'a str,
    position: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CursorError {
    #[error("source exceeds the YAMS byte limit")]
    SourceTooLong,
    #[error("cursor is outside the source")]
    OutOfBounds,
    #[error("cursor splits a UTF-8 character")]
    InvalidBoundary,
}

impl<'a> Cursor<'a> {
    /// Check the source size and byte boundary before any tokenization.
    pub fn new(source: &'a str, offset: usize) -> Result<Self, CursorError> {
        if source.len() > MAX_SOURCE_LEN {
            return Err(CursorError::SourceTooLong);
        }
        if offset > source.len() {
            return Err(CursorError::OutOfBounds);
        }
        if !source.is_char_boundary(offset) {
            return Err(CursorError::InvalidBoundary);
        }
        Ok(Self {
            source,
            position: u32::try_from(offset).map_err(|_| CursorError::OutOfBounds)?,
        })
    }
}

/// A member exposed by the graph for a one-based module instance.
#[must_use]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleMember {
    module: String,
    instance: NonZeroU32,
    member: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("module or member cannot be spelled in a YAMS source binding")]
pub struct InvalidModuleMember;

impl ModuleMember {
    pub fn new(
        module: &str,
        instance: NonZeroU32,
        member: &str,
    ) -> Result<Self, InvalidModuleMember> {
        // Only the member may be a keyword, e.g. lfo-1.out.
        if !matches!(lex(module).0.first().map(|t| &t.kind), Some(K::Ident(name)) if name == module)
            || lex(member)
                .0
                .first()
                .and_then(|token| token.kind.ident_text())
                != Some(member)
        {
            return Err(InvalidModuleMember);
        }
        Ok(Self {
            module: module.to_owned(),
            instance,
            member: member.to_owned(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Keyword,
    Output,
    Function,
    Constant,
    Input,
    Local,
    Parameter,
    State,
    Array,
    Delay,
    Source,
    Address,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Item {
    /// Exact replacement text, without automatically adding parentheses.
    pub text: String,
    pub kind: Kind,
    /// Argument list without the surrounding parentheses for callables.
    pub arguments: Option<&'static str>,
}

#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArgumentIndex(usize);

impl ArgumentIndex {
    /// Zero-based argument position, including an unfinished argument.
    #[must_use]
    pub fn as_usize(self) -> usize {
        self.0
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Signature {
    pub name: &'static str,
    pub arguments: &'static str,
    pub active: ArgumentIndex,
}

#[derive(Debug)]
pub struct Completion {
    /// Replace the entire identifier, even when the cursor is in its middle.
    pub replace: Span,
    pub items: Vec<Item>,
    pub signature: Option<Signature>,
}

struct Candidates<'a> {
    prefix: &'a str,
    items: Vec<Item>,
}

impl Candidates<'_> {
    fn add(&mut self, text: &str, kind: Kind) {
        if text.starts_with(self.prefix) {
            self.items.push(Item {
                text: text.to_owned(),
                kind,
                arguments: None,
            });
        }
    }

    fn function(&mut self, name: &str, arguments: &'static str) {
        if name.starts_with(self.prefix) {
            self.items.push(Item {
                text: name.to_owned(),
                kind: Kind::Function,
                arguments: Some(arguments),
            });
        }
    }

    fn statements(&mut self, program: &Program, dialect: Dialect, member: bool) {
        if !member && program.outputs.is_empty() {
            if program.body.is_empty() {
                self.add("arr", Kind::Keyword);
                self.add("state", Kind::Keyword);
                if !dialect.is_note() {
                    self.add("src", Kind::Keyword);
                }
                if dialect.has_params() {
                    self.add("param", Kind::Keyword);
                }
                if dialect == Dialect::Audio {
                    self.add("delay", Kind::Keyword);
                }
            }
            self.add("let", Kind::Keyword);
            for state in &program.states {
                self.add(&state.name.name, Kind::State);
            }
            if dialect == Dialect::Audio && !program.delays.is_empty() {
                self.function("delay_write", "d, x");
            }
        }
        let written = |channel| program.outputs.iter().any(|out| out.channel == channel);
        use OutChannel as O;
        if !member && !dialect.is_note() && program.outputs.is_empty() {
            self.add("out", Kind::Output);
        }
        if dialect == Dialect::Control && !member {
            for (slot, name) in (0u8..).zip(["out1", "out2", "out3", "out4"]) {
                if !(written(O::Out(slot)) || slot == 0 && written(O::Mono)) {
                    self.add(name, Kind::Output);
                }
            }
        }
        let fields: &[(&str, O)] = match dialect {
            Dialect::Audio if !written(O::Mono) => &[("left", O::Left), ("right", O::Right)],
            Dialect::Note | Dialect::NoteWithParams => &[
                ("pitch", O::Pitch),
                ("vel", O::Vel),
                ("dur", O::Dur),
                ("gate", O::Gate),
            ],
            _ => &[],
        };
        for &(name, channel) in fields {
            if !written(channel) {
                if member {
                    self.add(name, Kind::Output);
                } else {
                    self.add(&format!("out.{name}"), Kind::Output);
                }
            }
        }
    }

    fn values(&mut self, program: &Program, dialect: Dialect) {
        for stmt in &program.body {
            if let BodyStmt::Local(local) = stmt {
                self.add(&local.name.name, Kind::Local);
            }
        }
        for state in &program.states {
            self.add(&state.name.name, Kind::State);
        }
        if dialect.has_params() {
            for param in &program.params {
                self.add(&param.name.name, Kind::Parameter);
            }
        }
        if dialect.is_note() {
            for name in ["note_pitch", "note_vel", "note_dur", "tick"] {
                self.add(name, Kind::Input);
            }
        } else {
            for binding in &program.bindings {
                self.add(&binding.alias.name, Kind::Source);
            }
            for &(name, _) in MACRO_CATALOG.iter().chain(CONTEXT_CATALOG) {
                self.add(name, Kind::Input);
            }
        }
        if dialect.is_note() || dialect == Dialect::Control {
            for name in ["in1", "in2", "in3", "in4"] {
                self.add(name, Kind::Input);
            }
        }
        if dialect == Dialect::Audio {
            for name in ["in", "in_l", "in_r", "first_sample"] {
                self.add(name, Kind::Input);
            }
        }
    }
}

const SPECIAL: &[(&str, &str)] = &[
    ("len", "arr"),
    ("table_lin", "arr, x"),
    ("table_wrap", "arr, x"),
    ("scale_snap", "x, arr"),
    ("delay_read", "d, tap"),
    ("delay_write", "d, x"),
];

fn functions(
    dialect: Dialect,
    constant: bool,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    FUNCTION_CATALOG
        .iter()
        .filter_map(move |&(name, spec, args)| {
            let allowed = match spec.kind {
                FnKind::Stateless(_) => true,
                FnKind::Stateful(_) if constant => false,
                FnKind::Stateful(Stateful::DcBlock) => dialect == Dialect::Audio,
                FnKind::Stateful(Stateful::Z1) => !dialect.is_note(),
                FnKind::Stateful(_) => true,
            };
            allowed.then_some((name, args))
        })
        .chain(SPECIAL.iter().copied().filter(move |&(name, _)| {
            if constant {
                name == "len"
            } else {
                dialect == Dialect::Audio || !name.starts_with("delay_")
            }
        }))
}

/// Walk outwards past finished calls and index expressions. Commas in a
/// nested call never advance the enclosing function's argument.
fn signature(tokens: &[Token], dialect: Dialect, constant: bool) -> Option<Signature> {
    let mut depth = 0;
    let mut index = 0;
    for (pos, token) in tokens.iter().enumerate().rev() {
        match token.kind {
            K::RParen | K::RBracket => depth += 1,
            K::LParen | K::LBracket if depth > 0 => depth -= 1,
            K::Comma if depth == 0 => index += 1,
            K::LParen
                if pos > 0
                    && let K::Ident(callee) = &tokens[pos - 1].kind =>
            {
                let (name, arguments) =
                    functions(dialect, constant).find(|(name, _)| name == callee)?;
                return Some(Signature {
                    name,
                    arguments,
                    active: ArgumentIndex(index),
                });
            }
            _ => {}
        }
    }
    None
}

/// Look up the active call when the caret moves without requesting candidates.
#[must_use]
pub fn signature_at(cursor: Cursor<'_>, dialect: Dialect) -> Option<Signature> {
    let before = &cursor.source[..cursor.position as usize];
    if in_text(before) {
        return None;
    }
    let statement = before.rsplit(['\n', ';']).next()?;
    if !statement.contains('(') {
        return None;
    }
    let (tokens, _) = lex(statement);
    let first = &tokens.first()?.kind;
    let constant = matches!(first, K::State | K::Param | K::Arr)
        || (first.ident_text() == Some("delay")
            && matches!(tokens.get(1).map(|t| &t.kind), Some(K::Ident(_))));
    signature(&tokens, dialect, constant)
}

fn in_text(before: &str) -> bool {
    // Strings have no escapes and end at a newline. A quoted '#' is literal.
    let mut quoted = false;
    for byte in before.rsplit('\n').next().unwrap_or_default().bytes() {
        match byte {
            b'"' => quoted = !quoted,
            b'#' if !quoted => return true,
            _ => {}
        }
    }
    quoted
}

impl Candidates<'_> {
    fn expression(
        &mut self,
        program: &Program,
        dialect: Dialect,
        constant: bool,
        call: Option<&Signature>,
    ) {
        match call.map(|s| (s.name, s.active.as_usize())) {
            Some(("table_lin" | "table_wrap" | "len", 0) | ("scale_snap", 1)) => {
                for array in &program.arrays {
                    self.add(&array.name.name, Kind::Array);
                }
                return;
            }
            Some(("delay_read" | "delay_write", 0)) => {
                for delay in &program.delays {
                    self.add(&delay.name.name, Kind::Delay);
                }
                return;
            }
            _ => {}
        }
        if !constant {
            self.values(program, dialect);
            for array in &program.arrays {
                self.add(&array.name.name, Kind::Array);
            }
        }
        for name in ["pi", "tau", "e"] {
            self.add(name, Kind::Constant);
        }
        for (name, args) in functions(dialect, constant) {
            match name {
                "delay_write" => continue,
                "delay_read" if program.delays.is_empty() => continue,
                "len" | "table_lin" | "table_wrap" | "scale_snap" if program.arrays.is_empty() => {
                    continue;
                }
                _ => self.function(name, args),
            }
        }
    }

    fn addresses(&mut self, tokens: &[Token], source: &str, addresses: &[ModuleMember]) {
        match tokens {
            [] => {
                for address in addresses {
                    let instance = address.instance.get();
                    self.add(&format!("{}-{instance}", address.module), Kind::Address);
                }
            }
            [base, .., dot] if dot.kind == K::Dot => {
                let instance = match tokens {
                    [_, _] => 1,
                    [_, minus, number, _] if minus.kind == K::Minus => {
                        let span = number.span;
                        let Ok(instance) =
                            source[span.start as usize..span.end as usize].parse::<u32>()
                        else {
                            return;
                        };
                        instance
                    }
                    _ => return,
                };
                for address in addresses {
                    if base.kind.ident_text() == Some(&address.module)
                        && address.instance.get() == instance
                    {
                        self.add(&address.member, Kind::Address);
                    }
                }
            }
            _ => {}
        }
        self.items.sort_by(|a, b| a.text.cmp(&b.text));
        self.items.dedup();
    }
}

fn expects_value(last: &K) -> bool {
    matches!(
        last,
        K::Eq
            | K::LParen
            | K::LBracket
            | K::Comma
            | K::Question
            | K::Colon
            | K::Plus
            | K::Minus
            | K::Star
            | K::Slash
            | K::Percent
            | K::Caret
            | K::Bang
            | K::OrOr
            | K::AndAnd
            | K::EqEq
            | K::BangEq
            | K::Lt
            | K::Gt
            | K::Le
            | K::Ge
    )
}

/// Complete a buffer at the given cursor. Supply the available module members
/// for `src` bindings, or an empty slice when no patch is available.
#[must_use]
pub fn complete(cursor: Cursor<'_>, dialect: Dialect, addresses: &[ModuleMember]) -> Completion {
    let Cursor { source, position } = cursor;
    let before = &source[..position as usize];
    let mut result = Completion {
        replace: Span::new(position, position),
        items: Vec::new(),
        signature: None,
    };
    if in_text(before) {
        return result;
    }
    let (tokens, _) = lex(source);
    // A separator can span several lines, including the cursor's blank line.
    let end = tokens.partition_point(|token| {
        token.span.start < position
            && (token.span.end < position || token.kind.ident_text().is_none())
    });
    if let Some(token) = tokens.get(end)
        && token.span.start <= position
        && token.kind.ident_text().is_some()
    {
        result.replace = token.span;
    }
    let prior = &tokens[..end];
    let start = prior
        .iter()
        .rposition(|t| t.kind == K::Sep)
        .map_or(0, |i| i + 1);
    let statement = &prior[start..];
    let scope_end = prior
        .get(start)
        .map_or(result.replace.start, |t| t.span.start);
    let (program, _) = parse(&source[..scope_end as usize]);
    let mut choices = Candidates {
        prefix: &before[result.replace.start as usize..],
        items: Vec::new(),
    };
    match statement {
        [] => choices.statements(&program, dialect, false),
        [out, dot] if out.kind == K::Out && dot.kind == K::Dot => {
            choices.statements(&program, dialect, true)
        }
        [src, _, eq, rest @ ..] if src.kind == K::Src && eq.kind == K::Eq && !dialect.is_note() => {
            // The lexer splits an address into name, minus and instance.
            // Replace the whole module ID even before an existing "-1".
            if rest.iter().any(|token| token.kind == K::Dot) {
                choices.addresses(rest, source, addresses);
            } else {
                if let [base, minus, tail @ ..] = &tokens[start + 3..]
                    && base.kind.ident_text().is_some()
                    && base.span.start <= position
                    && minus.kind == K::Minus
                {
                    let end = match tail.first() {
                        Some(number) if matches!(number.kind, K::Number { is_int: true, .. }) => {
                            number.span.end
                        }
                        _ => minus.span.end,
                    };
                    if position <= end {
                        result.replace = Span::new(base.span.start, end);
                        choices.prefix = &before[base.span.start as usize..];
                    }
                }
                if rest
                    .first()
                    .is_none_or(|base| base.span.start == result.replace.start)
                {
                    choices.addresses(&[], source, addresses);
                }
            }
        }
        [first, .., last] if first.kind != K::Src => {
            let delay_decl = first.kind.ident_text() == Some("delay")
                && matches!(statement[1].kind, K::Ident(_));
            let write =
                first.kind.ident_text() == Some("delay_write") && statement[1].kind == K::LParen;
            if delay_decl || write || statement.iter().any(|t| t.kind == K::Eq) {
                let constant = delay_decl || matches!(first.kind, K::State | K::Param | K::Arr);
                result.signature = signature(statement, dialect, constant);
                if expects_value(&last.kind) {
                    choices.expression(&program, dialect, constant, result.signature.as_ref());
                }
            }
        }
        _ => {}
    }
    result.items = choices.items;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use Dialect::{Audio, Control, ModMatrix, Note, NoteWithParams};

    fn at(marked: &str, dialect: Dialect) -> Completion {
        let offset = marked.find('|').unwrap();
        let source = marked.replacen('|', "", 1);
        complete(Cursor::new(&source, offset).unwrap(), dialect, &[])
    }

    fn names(marked: &str, dialect: Dialect) -> Vec<String> {
        at(marked, dialect)
            .items
            .into_iter()
            .map(|item| item.text)
            .collect()
    }

    #[test]
    fn cursor_validates_byte_boundaries_and_limits() {
        assert_eq!(
            Cursor::new("å", 1).unwrap_err(),
            CursorError::InvalidBoundary
        );
        assert_eq!(Cursor::new("å", 3).unwrap_err(), CursorError::OutOfBounds);
        assert_eq!(
            Cursor::new(&"a".repeat(MAX_SOURCE_LEN + 1), 0).unwrap_err(),
            CursorError::SourceTooLong
        );
        let source = "# å\nout = phasorr(1)";
        let result = complete(
            Cursor::new(source, source.find("sorr").unwrap()).unwrap(),
            ModMatrix,
            &[],
        );
        let span = result.replace;
        assert_eq!(&source[span.start as usize..span.end as usize], "phasorr");
        assert_eq!(result.items[0].text, "phasor");
        assert_eq!(result.items[0].arguments, Some("rate[, sync]"));
    }

    #[test]
    fn scope_ends_before_current_statement() {
        let items = at(
            "src vib = lfo-1.out; state s = 0\nparam depth = 1\nlet a = vib\nlet b = |\nlet c = 1",
            Control,
        )
        .items;
        for (text, kind) in [
            ("vib", Kind::Source),
            ("depth", Kind::Parameter),
            ("s", Kind::State),
            ("a", Kind::Local),
        ] {
            assert!(items.iter().any(|i| i.kind == kind && i.text == text));
        }
        assert!(!items.iter().any(|i| matches!(i.text.as_str(), "b" | "c")));
        assert_eq!(
            names("let prev = 1; out = prev|", ModMatrix),
            ["prev", "prev"]
        );
        assert_eq!(names("let x = 1\n|\nout = x", ModMatrix), ["let", "out"]);
        assert!(names("let |", Audio).is_empty());
        assert!(names("out = 1 |", Audio).is_empty());
    }

    #[test]
    fn dialect_filters_inputs_functions_and_outputs() {
        assert_eq!(names("out = in|", Audio), ["in", "in_l", "in_r"]);
        assert_eq!(names("out = in|", Control), ["in1", "in2", "in3", "in4"]);
        assert!(names("out = in|", ModMatrix).is_empty());
        assert_eq!(
            names("out.pitch = note_|", Note),
            ["note_pitch", "note_vel", "note_dur"]
        );
        for name in ["velocity", "beat", "prev", "z1", "dc_block", "first_sample"] {
            assert!(!names("out.pitch = |", Note).iter().any(|s| s == name));
        }
        assert_eq!(names("out = dc|", Audio), ["dc_block"]);
        assert!(names("out = dc|", Control).is_empty());
        assert_eq!(names("out.left = in_l\nout.|", Audio), ["right"]);
        assert_eq!(names("out = in1; out|", Control), ["out2", "out3", "out4"]);
        assert_eq!(names("out.pitch = 60; out.|", Note), ["vel", "dur", "gate"]);
        assert!(names("pa|", Note).is_empty());
        assert_eq!(names("pa|", NoteWithParams), ["param"]);
    }

    #[test]
    fn nested_calls_track_active_argument_and_special_operands() {
        let sig = at("out = lerp(min(1, 2), (si|", ModMatrix)
            .signature
            .unwrap();
        assert_eq!(sig.name, "lerp");
        assert_eq!(sig.active.as_usize(), 1);
        assert_eq!(sig.arguments, "a, b, t");
        assert_eq!(
            names("arr steps = [1]; out = scale_snap(min(1,2), |", ModMatrix),
            ["steps"]
        );
        assert_eq!(names("delay d[4]; delay_write(|", Audio), ["d"]);
        assert_eq!(
            names("delay d[4]; out = delay_read(d, in_|", Audio),
            ["in_l", "in_r"]
        );
        assert!(names("param amount = pha|", Audio).is_empty());
        assert_eq!(names("arr a = [si|", ModMatrix), ["sign", "sin", "sigmoid"]);
    }

    #[test]
    fn suppress_comments_and_strings() {
        for source in [
            "# |",
            "let x = 2 # ph|",
            "param p = 1 \"# |",
            "param p = 1 \"a|b\"",
        ] {
            assert!(names(source, Audio).is_empty());
        }
        assert_eq!(names("param p = 1 \"#\"; out = ph|", Audio), ["phasor"]);
    }

    #[test]
    fn offered_calls_compile_in_each_dialect() {
        for dialect in [ModMatrix, Control, Audio, Note, NoteWithParams] {
            let options = crate::CompileOptions {
                audio_rate: dialect == Audio,
                control_ports: dialect == Control,
                note_event: dialect.is_note(),
                ..Default::default()
            };
            let output = if dialect.is_note() {
                "out.pitch"
            } else {
                "out"
            };
            for (name, args) in functions(dialect, false) {
                let mut header = "";
                let mut statement = "";
                let call = match name {
                    "delay_read" | "delay_write" => {
                        header = "delay d[4]\n";
                        statement = "delay_write(d, 1)\n";
                        "delay_read(d, 1)".to_owned()
                    }
                    "len" | "table_lin" | "table_wrap" | "scale_snap" => {
                        header = "arr a = [0, 2, 4]\n";
                        format!("{name}({})", args.replace("arr", "a").replace('x', "1"))
                    }
                    _ => format!(
                        "{name}({})",
                        vec!["1"; args.split_terminator(',').count()].join(", ")
                    ),
                };
                let source = format!("{header}{statement}{output} = {call}");
                let (program, diagnostics) = if dialect == NoteWithParams {
                    crate::compile::compile_note_with_params(&source, options.control_rate)
                } else {
                    crate::compile(&source, &options)
                };
                assert!(program.is_some(), "{dialect:?} {source}: {diagnostics:?}");
            }
        }
    }

    #[test]
    fn module_members_are_scoped_to_instance() {
        let first = NonZeroU32::MIN;
        let addresses = [
            ModuleMember::new("lfo", first, "out").unwrap(),
            ModuleMember::new("lfo", NonZeroU32::new(2).unwrap(), "rate").unwrap(),
            ModuleMember::new("lfo", first, "freq").unwrap(),
        ];
        assert!(ModuleMember::new("out", first, "rate").is_err());
        assert!(ModuleMember::new("lfo", first, "bad/path").is_err());
        let suggest = |source: &str| {
            complete(
                Cursor::new(source, source.len()).unwrap(),
                ModMatrix,
                &addresses,
            )
            .items
            .into_iter()
            .map(|i| i.text)
            .collect::<Vec<_>>()
        };
        let source = "src a = lfo-1.out";
        for offset in ["src a = lf", "src a = lfo-", "src a = lfo-1"] {
            let completion = complete(
                Cursor::new(source, offset.len()).unwrap(),
                ModMatrix,
                &addresses,
            );
            let span = completion.replace;
            assert_eq!(&source[span.start as usize..span.end as usize], "lfo-1");
        }
        assert!(suggest("src a = lfo-1 ").is_empty());
        assert_eq!(suggest("src a = lfo-"), ["lfo-1", "lfo-2"]);
        assert_eq!(suggest("src a = lf"), ["lfo-1", "lfo-2"]);
        assert_eq!(suggest("src a = lfo-1."), ["freq", "out"]);
        assert_eq!(suggest("src a = lfo.o"), ["out"]);
        assert_eq!(suggest("src a = lfo-2."), ["rate"]);
    }
}
