//! Portable parser construction. Compiler/program/cache ownership is separate.
use crate::{
    ast::*,
    diag::Diagnostic,
    portable_storage::{
        PortableLexStorageQuote, PortableScriptStorageError, ScriptStorageBytes, bytes, push,
        reserve, text,
    },
    span::Span,
};
use std::convert::Infallible;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct ParserStorageEntries(usize);
impl ParserStorageEntries {
    pub const fn get(self) -> usize {
        self.0
    }
}
#[derive(Clone, Copy)]
pub(crate) enum Root {
    Bindings,
    Arrays,
    States,
    Params,
    Delays,
    Body,
    Outputs,
}
impl Root {
    fn index(self) -> usize {
        match self {
            Self::Bindings => 0,
            Self::Arrays => 1,
            Self::States => 2,
            Self::Params => 3,
            Self::Delays => 4,
            Self::Body => 5,
            Self::Outputs => 6,
        }
    }
}
pub(crate) const MAX_PARSER_MESSAGE_BYTES: usize =
    "expected `left`, `right`, `pitch`, `vel`, `dur`, or `gate` after `out.`".len();
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct PortableParserStorageQuote {
    lexer: PortableLexStorageQuote,
    roots: [ParserStorageEntries; 7],
    children: ParserStorageEntries,
    lists: ParserStorageEntries,
    diagnostics: ParserStorageEntries,
    parser: ScriptStorageBytes,
    peak: ScriptStorageBytes,
}
impl PortableParserStorageQuote {
    pub fn for_source(source: &str) -> Result<Self, PortableScriptStorageError> {
        let lexer = PortableLexStorageQuote::for_source(source)?;
        let n = source
            .len()
            .checked_add(1)
            .ok_or(PortableScriptStorageError::Layout)?;
        let mul = |factor| {
            n.checked_mul(factor)
                .ok_or(PortableScriptStorageError::Layout)
        };
        let children = mul(3)?;
        let lists = mul(2)?;
        let diagnostics = mul(16)?
            .checked_add(128)
            .ok_or(PortableScriptStorageError::Layout)?;
        let roots = [
            source.matches("src").count(),
            source.matches("arr").count(),
            source.matches("state").count(),
            source.matches("param").count(),
            source.matches("delay").count(),
            source.bytes().filter(|b| *b == b'=').count() + source.matches("delay_write").count(),
            source.matches("out").count(),
        ]
        .map(ParserStorageEntries);
        let parser = bytes::<Binding>(roots[0].get())?
            .add(bytes::<ArrayDecl>(roots[1].get())?)?
            .add(bytes::<StateDecl>(roots[2].get())?)?
            .add(bytes::<ParamDecl>(roots[3].get())?)?
            .add(bytes::<DelayDecl>(roots[4].get())?)?
            .add(bytes::<BodyStmt>(roots[5].get())?)?
            .add(bytes::<Output>(roots[6].get())?)?
            .add(bytes::<Expr>(children)?)?
            .add(bytes::<Expr>(mul(8)?)?)?
            .add(bytes::<u8>(source.len())?)?
            .add(bytes::<Diagnostic>(
                diagnostics
                    .checked_mul(2)
                    .ok_or(PortableScriptStorageError::Layout)?,
            )?)?
            .add(bytes::<u8>(
                diagnostics
                    .checked_mul(MAX_PARSER_MESSAGE_BYTES)
                    .ok_or(PortableScriptStorageError::Layout)?,
            )?)?;
        Ok(Self {
            lexer,
            roots,
            children: ParserStorageEntries(children),
            lists: ParserStorageEntries(lists),
            diagnostics: ParserStorageEntries(diagnostics),
            parser,
            peak: lexer.backing_bytes().add(parser)?,
        })
    }
    pub const fn lexer(self) -> PortableLexStorageQuote {
        self.lexer
    }
    pub const fn parser_backing_bound(self) -> ScriptStorageBytes {
        self.parser
    }
    pub const fn construction_backing_bound(self) -> ScriptStorageBytes {
        self.peak
    }
    pub const fn child_slots(self) -> ParserStorageEntries {
        self.children
    }
    pub const fn list_items(self) -> ParserStorageEntries {
        self.lists
    }
    pub const fn diagnostic_slots(self) -> ParserStorageEntries {
        self.diagnostics
    }
}
pub(crate) trait ParserStorage {
    type Error;
    fn root<T>(&mut self, kind: Root) -> Vec<T>;
    fn push_root<T>(&mut self, out: &mut Vec<T>, value: T);
    fn push_list(&mut self, out: &mut Vec<Expr>, value: Expr);
    fn text(&mut self, source: &str) -> String;
    fn child(&mut self, value: Expr) -> ExprChild;
    fn diagnostic(&mut self, out: &mut Vec<Diagnostic>, span: Span, message: &'static str);
    fn compact(&mut self, diags: Vec<Diagnostic>) -> Vec<Diagnostic>;
    fn failed(&self) -> bool;
    fn finish(self) -> Result<(), Self::Error>;
}
pub(crate) struct Host;
impl ParserStorage for Host {
    type Error = Infallible;
    fn root<T>(&mut self, _: Root) -> Vec<T> {
        Vec::new()
    }
    fn push_root<T>(&mut self, out: &mut Vec<T>, value: T) {
        out.push(value);
    }
    fn push_list(&mut self, out: &mut Vec<Expr>, value: Expr) {
        out.push(value);
    }
    fn text(&mut self, source: &str) -> String {
        source.to_owned()
    }
    fn child(&mut self, value: Expr) -> ExprChild {
        ExprChild::new(value)
    }
    fn diagnostic(&mut self, out: &mut Vec<Diagnostic>, span: Span, message: &'static str) {
        out.push(Diagnostic::error(span, message));
    }
    fn compact(&mut self, diags: Vec<Diagnostic>) -> Vec<Diagnostic> {
        diags
    }
    fn failed(&self) -> bool {
        false
    }
    fn finish(self) -> Result<(), Self::Error> {
        Ok(())
    }
}
pub(crate) struct Bounded {
    quote: PortableParserStorageQuote,
    failure: Option<PortableScriptStorageError>,
    children: usize,
    lists: usize,
    copied: usize,
    #[cfg(test)]
    fault_after: Option<usize>,
    #[cfg(test)]
    attempts: usize,
}
impl Bounded {
    pub(crate) fn new(
        quote: PortableParserStorageQuote,
        diags: Vec<Diagnostic>,
    ) -> Result<(Self, Vec<Diagnostic>), PortableScriptStorageError> {
        let mut output = reserve(quote.diagnostics.get(), "parser diagnostics")?;
        for diag in diags {
            push(&mut output, diag, "parser diagnostics")?;
        }
        Ok((
            Self {
                quote,
                failure: None,
                children: 0,
                lists: 0,
                copied: 0,
                #[cfg(test)]
                fault_after: None,
                #[cfg(test)]
                attempts: 0,
            },
            output,
        ))
    }
    fn before_allocation(&mut self) -> bool {
        #[cfg(test)]
        {
            if self.failed() {
                return false;
            }
            self.attempts += 1;
            if let Some(left) = self.fault_after.as_mut() {
                if *left == 0 {
                    self.failure = Some(PortableScriptStorageError::Allocation(
                        "injected parser allocation",
                    ));
                    return false;
                }
                *left -= 1;
            }
        }
        !self.failed()
    }
    #[cfg(test)]
    pub(crate) fn fail_after(&mut self, count: usize) {
        self.fault_after = Some(count);
        self.attempts = 0;
    }
    #[cfg(test)]
    pub(crate) fn allocation_attempts(&self) -> usize {
        self.attempts
    }
    fn accept<T>(&mut self, result: Result<T, PortableScriptStorageError>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                if self.failure.is_none() {
                    self.failure = Some(error);
                }
                None
            }
        }
    }
    fn debit(
        &mut self,
        amount: usize,
        used: usize,
        limit: usize,
        name: &'static str,
    ) -> Option<usize> {
        self.accept(
            used.checked_add(amount)
                .filter(|next| *next <= limit)
                .ok_or(PortableScriptStorageError::Capacity(name)),
        )
    }
}
impl ParserStorage for Bounded {
    type Error = PortableScriptStorageError;
    fn root<T>(&mut self, kind: Root) -> Vec<T> {
        if self.failed() {
            return Vec::new();
        }
        let count = self.quote.roots[kind.index()].get();
        if count > 0 && !self.before_allocation() {
            return Vec::new();
        }
        self.accept(reserve(count, "parser roots"))
            .unwrap_or_default()
    }
    fn push_root<T>(&mut self, out: &mut Vec<T>, value: T) {
        if self.failed() {
            return;
        }
        self.accept(push(out, value, "parser roots"));
    }
    fn push_list(&mut self, out: &mut Vec<Expr>, value: Expr) {
        if self.failed() {
            return;
        }
        let Some(next) = self.debit(
            1,
            self.lists,
            self.quote.lists.get(),
            "parser list aggregate",
        ) else {
            return;
        };
        if out.len() == out.capacity() {
            let target = if out.capacity() == 0 {
                Some(1)
            } else {
                out.capacity().checked_mul(2)
            };
            let Some(target) = self.accept(target.ok_or(PortableScriptStorageError::Layout)) else {
                return;
            };
            if !self.before_allocation() {
                return;
            }
            if self.accept(grow_list(out, target)).is_none() {
                return;
            }
        }
        if self.accept(push(out, value, "parser list")).is_some() {
            self.lists = next;
        }
    }
    fn text(&mut self, source: &str) -> String {
        if self.failed() {
            return String::new();
        }
        let Some(next) = self.debit(
            source.len(),
            self.copied,
            self.quote.lexer.source_bytes().get(),
            "parser copied text",
        ) else {
            return String::new();
        };
        if !source.is_empty() && !self.before_allocation() {
            return String::new();
        }
        match self.accept(text(source)) {
            Some(value) => {
                self.copied = next;
                value
            }
            None => String::new(),
        }
    }
    fn child(&mut self, value: Expr) -> ExprChild {
        if self.failed() {
            return ExprChild::failed();
        }
        let Some(next) = self.debit(
            1,
            self.children,
            self.quote.children.get(),
            "parser child aggregate",
        ) else {
            return ExprChild::failed();
        };
        if !self.before_allocation() {
            return ExprChild::failed();
        }
        match self.accept(ExprChild::try_new(value)) {
            Some(child) => {
                self.children = next;
                child
            }
            None => ExprChild::failed(),
        }
    }
    fn diagnostic(&mut self, out: &mut Vec<Diagnostic>, span: Span, message: &'static str) {
        if self.failed() {
            return;
        }
        if message.len() > MAX_PARSER_MESSAGE_BYTES {
            self.accept::<()>(Err(PortableScriptStorageError::Capacity(
                "parser message length",
            )));
            return;
        }
        if out.len() == out.capacity() {
            self.accept::<()>(Err(PortableScriptStorageError::Capacity(
                "parser diagnostics",
            )));
            return;
        }
        if !self.before_allocation() {
            return;
        }
        let Some(message) = self.accept(text(message)) else {
            return;
        };
        self.accept(push(
            out,
            Diagnostic::error(span, message),
            "parser diagnostics",
        ));
    }
    fn compact(&mut self, diags: Vec<Diagnostic>) -> Vec<Diagnostic> {
        if self.failed() {
            return Vec::new();
        }
        if !diags.is_empty() && !self.before_allocation() {
            return Vec::new();
        }
        let Some(mut output) = self.accept(reserve(diags.len(), "parser diagnostic output")) else {
            return Vec::new();
        };
        for diag in diags {
            if self
                .accept(push(&mut output, diag, "parser diagnostic output"))
                .is_none()
            {
                return Vec::new();
            }
        }
        output
    }
    fn failed(&self) -> bool {
        self.failure.is_some()
    }
    fn finish(self) -> Result<(), Self::Error> {
        match self.failure {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}
fn grow_list(out: &mut Vec<Expr>, target: usize) -> Result<(), PortableScriptStorageError> {
    grow_list_with(out, target, |out, additional| {
        out.try_reserve_exact(additional)
    })
}
fn grow_list_with(
    out: &mut Vec<Expr>,
    target: usize,
    allocate: impl FnOnce(&mut Vec<Expr>, usize) -> Result<(), std::collections::TryReserveError>,
) -> Result<(), PortableScriptStorageError> {
    let _layout = bytes::<Expr>(target)?;
    let additional = target
        .checked_sub(out.len())
        .ok_or(PortableScriptStorageError::Layout)?;
    allocate(out, additional).map_err(|_| PortableScriptStorageError::Allocation("parser list"))?;
    if out.capacity() != target {
        return Err(PortableScriptStorageError::Capacity("parser list grant"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn expr() -> Expr {
        Expr::Number {
            value: 1.0,
            unit: None,
            span: Span::new(0, 1),
        }
    }
    #[test]
    fn real_list_growth_preserves_old_items_on_allocator_and_grant_refusal() {
        let fail = Vec::<u8>::new().try_reserve_exact(usize::MAX).unwrap_err();
        let mut out = reserve(1, "test list").unwrap();
        push(&mut out, expr(), "test list").unwrap();
        assert_eq!(
            grow_list_with(&mut out, 2, |_, _| Err(fail)),
            Err(PortableScriptStorageError::Allocation("parser list"))
        );
        assert_eq!(
            grow_list_with(&mut out, 2, |out, n| out.try_reserve_exact(n + 1)),
            Err(PortableScriptStorageError::Capacity("parser list grant"))
        );
        assert_eq!(out, [expr()]);
        assert_eq!(
            bytes::<Expr>(usize::MAX),
            Err(PortableScriptStorageError::Layout)
        );
    }
    #[test]
    fn aggregate_counters_root_capacity_and_message_guard_refuse_without_partial_acceptance() {
        let quote = PortableParserStorageQuote::for_source("out = 1").unwrap();
        let (mut storage, _) = Bounded::new(quote, Vec::new()).unwrap();
        storage.quote.children = ParserStorageEntries(0);
        let child = storage.child(expr());
        assert_eq!(child.capacity(), 0);
        assert!(storage.finish().is_err());
        let (mut storage, _) = Bounded::new(quote, Vec::new()).unwrap();
        storage.quote.lists = ParserStorageEntries(0);
        let mut list = Vec::new();
        storage.push_list(&mut list, expr());
        assert!(list.is_empty());
        assert!(storage.finish().is_err());
        let (mut storage, _) = Bounded::new(quote, Vec::new()).unwrap();
        storage.copied = quote.lexer.source_bytes().get();
        assert_eq!(storage.text("x"), "");
        assert!(storage.finish().is_err());
        let (mut storage, _) = Bounded::new(quote, Vec::new()).unwrap();
        let mut roots: Vec<Expr> = Vec::new();
        storage.push_root(&mut roots, expr());
        assert!(roots.is_empty());
        assert!(storage.finish().is_err());
        let (mut storage, _) = Bounded::new(quote, Vec::new()).unwrap();
        let mut diagnostics = Vec::new();
        storage.diagnostic(&mut diagnostics, Span::new(0, 0), "expected expression");
        assert!(diagnostics.is_empty());
        assert!(storage.finish().is_err());
    }
}
