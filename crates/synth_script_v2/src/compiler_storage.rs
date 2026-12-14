//! Fallible native compiler owners; Host uses the same emission with growing storage.
use super::{ArrayEntry, BindingEntry, SourceInput, StateEntry};
use crate::bytecode::{
    MAX_ARRAY_STORAGE, MAX_INSTRUCTIONS, MAX_SOURCE_LEN, MAX_SOURCES, Op, RegOp,
};
use crate::unit::ScriptParamDecl;
use crate::{
    Diagnostic, PortableParserStorageQuote, PortableScriptStorageError, Severity, Span,
    parser_storage::MAX_PARSER_MESSAGE_BYTES,
    portable_storage::{
        PortableLexStorageQuote, ScriptSourceBytes, ScriptStorageBytes, bytes, push, reserve, text,
    },
};
use std::{
    convert::Infallible,
    fmt::{self, Write},
};

#[derive(Clone, Copy)]
pub(super) enum Table {
    Code,
    RegCode,
    Constants,
    Inputs,
    Bindings,
    Arrays,
    States,
    Params,
    Locals,
    Diagnostics,
}
impl Table {
    const fn index(self) -> usize {
        self as usize
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct CompilerStorageEntries(usize);
impl CompilerStorageEntries {
    pub const fn get(self) -> usize {
        self.0
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
struct CompilerMessageBytes(usize);
impl CompilerMessageBytes {
    fn new(value: usize) -> Result<Self, PortableScriptStorageError> {
        let _layout = bytes::<u8>(value)?;
        Ok(Self(value))
    }
    const fn get(self) -> usize {
        self.0
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct PortableCompileStorageQuote {
    capacities: [CompilerStorageEntries; 10],
    source_bytes: ScriptSourceBytes,
    messages: CompilerMessageBytes,
    message_max: CompilerMessageBytes,
    construction: ScriptStorageBytes,
    program: ScriptStorageBytes,
    diagnostics: ScriptStorageBytes,
}
impl PortableCompileStorageQuote {
    pub fn for_source(source: &str) -> Result<Self, PortableScriptStorageError> {
        let preflight = bytes::<Diagnostic>(1)?.add(bytes::<u8>(128)?)?;
        if source.len() > MAX_SOURCE_LEN {
            let mut capacities = [CompilerStorageEntries(0); 10];
            capacities[Table::Diagnostics.index()] = CompilerStorageEntries(1);
            return Ok(Self {
                capacities,
                source_bytes: PortableLexStorageQuote::for_source("")?.source_bytes(),
                messages: CompilerMessageBytes::new(128)?,
                message_max: CompilerMessageBytes::new(128)?,
                construction: preflight,
                program: bytes::<u8>(0)?,
                diagnostics: preflight,
            });
        }
        let parser = PortableParserStorageQuote::for_source(source)?;
        let n = source
            .len()
            .checked_add(1)
            .ok_or(PortableScriptStorageError::Layout)?;
        let mul = |k| n.checked_mul(k).ok_or(PortableScriptStorageError::Layout);
        let added_diags = mul(32)?
            .checked_add(128)
            .ok_or(PortableScriptStorageError::Layout)?;
        let diags = parser
            .diagnostic_slots()
            .get()
            .checked_add(added_diags)
            .ok_or(PortableScriptStorageError::Layout)?;
        let message_max = source
            .len()
            .checked_mul(2)
            .and_then(|x| x.checked_add(256))
            .ok_or(PortableScriptStorageError::Layout)?;
        let messages = parser
            .diagnostic_slots()
            .get()
            .checked_mul(MAX_PARSER_MESSAGE_BYTES)
            .and_then(|x| added_diags.checked_mul(256).and_then(|y| x.checked_add(y)))
            .and_then(|x| source.len().checked_mul(4).and_then(|y| x.checked_add(y)))
            .ok_or(PortableScriptStorageError::Layout)?;
        let count = mul(128)?;
        let capacities = [
            count,
            count,
            count,
            count,
            0,
            source.matches("arr").count(),
            source.matches("state").count(),
            0,
            source.bytes().filter(|b| *b == b'=').count(),
            diags,
        ]
        .map(CompilerStorageEntries);
        let arrays = bytes::<Op>(count)?
            .add(bytes::<RegOp>(count)?)?
            .add(bytes::<f32>(count)?)?
            .add(bytes::<SourceInput>(count)?)?
            .add(bytes::<Diagnostic>(diags)?)?;
        let compiler = arrays
            .add(arrays)?
            .add(bytes::<BindingEntry>(0)?)?
            .add(bytes::<ArrayEntry>(
                capacities[Table::Arrays.index()].get(),
            )?)?
            .add(bytes::<StateEntry>(
                capacities[Table::States.index()].get(),
            )?)?
            .add(bytes::<ScriptParamDecl>(0)?)?
            .add(bytes::<String>(capacities[Table::Locals.index()].get())?)?
            .add(bytes::<u8>(source.len())?)?
            .add(bytes::<u8>(messages)?)?;
        let program = bytes::<RegOp>(MAX_INSTRUCTIONS)?
            .add(bytes::<f32>(MAX_INSTRUCTIONS + MAX_ARRAY_STORAGE)?)?
            .add(bytes::<SourceInput>(MAX_SOURCES)?)?;
        let diagnostics = bytes::<Diagnostic>(diags)?.add(bytes::<u8>(messages)?)?;
        Ok(Self {
            capacities,
            source_bytes: parser.lexer().source_bytes(),
            messages: CompilerMessageBytes::new(messages)?,
            message_max: CompilerMessageBytes::new(message_max)?,
            construction: parser
                .construction_backing_bound()
                .add(compiler)?
                .add(preflight)?,
            program,
            diagnostics,
        })
    }
    pub const fn construction_backing_bound(self) -> ScriptStorageBytes {
        self.construction
    }
    pub const fn program_backing_bound(self) -> ScriptStorageBytes {
        self.program
    }
    /// Maximum output diagnostics, including the single oversized-source preflight.
    pub const fn diagnostic_slots(self) -> CompilerStorageEntries {
        self.capacities[Table::Diagnostics.index()]
    }
    pub const fn diagnostic_backing_bound(self) -> ScriptStorageBytes {
        self.diagnostics
    }
}
pub(super) trait Storage {
    type Error;
    fn root<T>(&mut self, table: Table) -> Vec<T>;
    fn push<T>(&mut self, out: &mut Vec<T>, value: T);
    fn text(&mut self, source: &str) -> String;
    fn diagnostic(
        &mut self,
        out: &mut Vec<Diagnostic>,
        span: Span,
        severity: Severity,
        message: impl fmt::Display,
    );
    fn migrate(&mut self, diags: Vec<Diagnostic>) -> Vec<Diagnostic>;
    fn compact<T>(&mut self, out: Vec<T>) -> Vec<T>;
    fn failed(&self) -> bool;
    fn finish(self) -> Result<(), Self::Error>;
}
pub(super) struct Host;
impl Storage for Host {
    type Error = Infallible;
    fn root<T>(&mut self, _: Table) -> Vec<T> {
        Vec::new()
    }
    fn push<T>(&mut self, out: &mut Vec<T>, value: T) {
        out.push(value);
    }
    fn text(&mut self, source: &str) -> String {
        source.to_owned()
    }
    fn diagnostic(
        &mut self,
        out: &mut Vec<Diagnostic>,
        span: Span,
        severity: Severity,
        message: impl fmt::Display,
    ) {
        out.push(Diagnostic {
            span,
            severity,
            message: message.to_string(),
        });
    }
    fn migrate(&mut self, diags: Vec<Diagnostic>) -> Vec<Diagnostic> {
        diags
    }
    fn compact<T>(&mut self, out: Vec<T>) -> Vec<T> {
        out
    }
    fn failed(&self) -> bool {
        false
    }
    fn finish(self) -> Result<(), Self::Error> {
        Ok(())
    }
}
pub(super) struct Bounded {
    quote: PortableCompileStorageQuote,
    failure: Option<PortableScriptStorageError>,
    copied: usize,
    messages: usize,
    #[cfg(test)]
    fault_after: Option<usize>,
    #[cfg(test)]
    attempts: usize,
}
impl Bounded {
    pub(super) fn new(quote: PortableCompileStorageQuote) -> Self {
        Self {
            quote,
            failure: None,
            copied: 0,
            messages: 0,
            #[cfg(test)]
            fault_after: None,
            #[cfg(test)]
            attempts: 0,
        }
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
    fn allocation(&mut self) -> bool {
        #[cfg(test)]
        {
            if self.failed() {
                return false;
            }
            self.attempts += 1;
            if let Some(left) = self.fault_after.as_mut() {
                if *left == 0 {
                    self.failure = Some(PortableScriptStorageError::Allocation(
                        "injected compiler allocation",
                    ));
                    return false;
                }
                *left -= 1;
            }
        }
        !self.failed()
    }
    fn debit(
        &mut self,
        used: usize,
        added: usize,
        limit: usize,
        name: &'static str,
    ) -> Option<usize> {
        self.accept(
            used.checked_add(added)
                .filter(|x| *x <= limit)
                .ok_or(PortableScriptStorageError::Capacity(name)),
        )
    }
    #[cfg(test)]
    pub(super) fn fail_after(&mut self, after: usize) {
        self.fault_after = Some(after);
        self.attempts = 0;
    }
    #[cfg(test)]
    pub(super) fn attempts(&self) -> usize {
        self.attempts
    }
}
impl Storage for Bounded {
    type Error = PortableScriptStorageError;
    fn root<T>(&mut self, table: Table) -> Vec<T> {
        if self.failed() {
            return Vec::new();
        }
        let count = self.quote.capacities[table.index()].get();
        if count > 0 && !self.allocation() {
            return Vec::new();
        }
        self.accept(reserve(count, "compiler table"))
            .unwrap_or_default()
    }
    fn push<T>(&mut self, out: &mut Vec<T>, value: T) {
        if !self.failed() {
            self.accept(push(out, value, "compiler table"));
        }
    }
    fn text(&mut self, source: &str) -> String {
        if self.failed() {
            return String::new();
        }
        let Some(next) = self.debit(
            self.copied,
            source.len(),
            self.quote.source_bytes.get(),
            "compiler text",
        ) else {
            return String::new();
        };
        if !source.is_empty() && !self.allocation() {
            return String::new();
        }
        match self.accept(text(source)) {
            Some(out) => {
                self.copied = next;
                out
            }
            None => String::new(),
        }
    }
    fn diagnostic(
        &mut self,
        out: &mut Vec<Diagnostic>,
        span: Span,
        severity: Severity,
        message: impl fmt::Display,
    ) {
        if self.failed() {
            return;
        }
        if out.len() == out.capacity() {
            self.accept::<()>(Err(PortableScriptStorageError::Capacity(
                "compiler diagnostics",
            )));
            return;
        }
        let Some(length) = self.accept(formatted_len(&message, self.quote.message_max.get()))
        else {
            return;
        };
        let Some(next) = self.debit(
            self.messages,
            length,
            self.quote.messages.get(),
            "compiler messages",
        ) else {
            return;
        };
        if length > 0 && !self.allocation() {
            return;
        }
        let Some(message) = self.accept(formatted(&message, length)) else {
            return;
        };
        if self
            .accept(push(
                out,
                Diagnostic {
                    span,
                    severity,
                    message,
                },
                "compiler diagnostics",
            ))
            .is_some()
        {
            self.messages = next;
        }
    }
    fn migrate(&mut self, diags: Vec<Diagnostic>) -> Vec<Diagnostic> {
        let mut out = self.root(Table::Diagnostics);
        for diag in diags {
            if self.failed() {
                break;
            }
            let Some(next) = self.debit(
                self.messages,
                diag.message.capacity(),
                self.quote.messages.get(),
                "compiler parser messages",
            ) else {
                break;
            };
            self.push(&mut out, diag);
            self.messages = next;
        }
        out
    }
    fn compact<T>(&mut self, out: Vec<T>) -> Vec<T> {
        if self.failed() {
            return Vec::new();
        }
        if !out.is_empty() && !self.allocation() {
            return Vec::new();
        }
        let Some(mut compact) = self.accept(reserve(out.len(), "compiler output")) else {
            return Vec::new();
        };
        for value in out {
            self.push(&mut compact, value);
        }
        compact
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
struct Count {
    bytes: usize,
    max: usize,
}
impl fmt::Write for Count {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        self.bytes = self
            .bytes
            .checked_add(value.len())
            .filter(|x| *x <= self.max)
            .ok_or(fmt::Error)?;
        Ok(())
    }
}
fn formatted_len(
    value: &impl fmt::Display,
    maximum: usize,
) -> Result<usize, PortableScriptStorageError> {
    let mut count = Count {
        bytes: 0,
        max: maximum,
    };
    write!(count, "{value}")
        .map_err(|_| PortableScriptStorageError::Capacity("compiler formatted message"))?;
    Ok(count.bytes)
}
struct Exact<'a> {
    out: &'a mut String,
}
impl fmt::Write for Exact<'_> {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        if value.len() > self.out.capacity().saturating_sub(self.out.len()) {
            return Err(fmt::Error);
        }
        self.out.push_str(value);
        Ok(())
    }
}
fn formatted(
    value: &impl fmt::Display,
    length: usize,
) -> Result<String, PortableScriptStorageError> {
    formatted_with(value, length, |out, n| out.try_reserve_exact(n))
}
fn formatted_with(
    value: &impl fmt::Display,
    length: usize,
    allocate: impl FnOnce(&mut String, usize) -> Result<(), std::collections::TryReserveError>,
) -> Result<String, PortableScriptStorageError> {
    let _layout = bytes::<u8>(length)?;
    let mut out = String::new();
    allocate(&mut out, length)
        .map_err(|_| PortableScriptStorageError::Allocation("compiler formatted text"))?;
    if out.capacity() != length {
        return Err(PortableScriptStorageError::Capacity(
            "compiler formatted grant",
        ));
    }
    write!(Exact { out: &mut out }, "{value}")
        .map_err(|_| PortableScriptStorageError::Capacity("compiler formatted write"))?;
    if out.len() != length {
        return Err(PortableScriptStorageError::Capacity(
            "compiler formatted length",
        ));
    }
    Ok(out)
}
pub(super) fn preflight(
    message: impl fmt::Display,
) -> Result<Vec<Diagnostic>, PortableScriptStorageError> {
    let length = formatted_len(&message, 128)?;
    let mut out = reserve(1, "compiler preflight")?;
    let message = formatted(&message, length)?;
    push(
        &mut out,
        Diagnostic::error(Span::new(0, 0), message),
        "compiler preflight",
    )?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_formatted_storage_rejects_allocator_grant_write_count_and_layout_faults() {
        let failure = String::new().try_reserve_exact(usize::MAX).unwrap_err();
        assert_eq!(
            formatted_with(&"x", 1, |_, _| Err(failure)),
            Err(PortableScriptStorageError::Allocation(
                "compiler formatted text"
            ))
        );
        assert_eq!(
            formatted_with(&"x", 1, |out, n| out.try_reserve_exact(n + 1)),
            Err(PortableScriptStorageError::Capacity(
                "compiler formatted grant"
            ))
        );
        assert_eq!(
            formatted(&"xx", 1),
            Err(PortableScriptStorageError::Capacity(
                "compiler formatted write"
            ))
        );
        assert_eq!(
            formatted(&"x", 2),
            Err(PortableScriptStorageError::Capacity(
                "compiler formatted length"
            ))
        );
        assert_eq!(
            formatted_len(&"xxx", 2),
            Err(PortableScriptStorageError::Capacity(
                "compiler formatted message"
            ))
        );
        assert!(
            Count {
                bytes: usize::MAX,
                max: usize::MAX
            }
            .write_str("x")
            .is_err()
        );
        assert_eq!(
            formatted(&"x", usize::MAX),
            Err(PortableScriptStorageError::Layout)
        );
        assert_eq!(
            bytes::<Op>(usize::MAX),
            Err(PortableScriptStorageError::Layout)
        );
        assert_eq!(
            formatted(
                &format_args!("index {} {}", f32::MAX, -f32::MAX),
                formatted_len(&format_args!("index {} {}", f32::MAX, -f32::MAX), 128).unwrap()
            )
            .unwrap(),
            format!("index {} {}", f32::MAX, -f32::MAX)
        );
    }
    #[test]
    fn actual_compiler_aggregate_and_insert_guards_latch_without_publishing_owned_text() {
        let quote = PortableCompileStorageQuote::for_source("out.vel = 1").unwrap();
        let mut storage = Bounded::new(quote);
        storage.quote.source_bytes = PortableLexStorageQuote::for_source("")
            .unwrap()
            .source_bytes();
        assert_eq!(storage.text("x"), "");
        assert!(storage.finish().is_err());
        let mut storage = Bounded::new(quote);
        storage.quote.messages = CompilerMessageBytes::new(0).unwrap();
        let mut diags = storage.root(Table::Diagnostics);
        storage.diagnostic(&mut diags, Span::new(0, 0), Severity::Warning, "x");
        assert!(diags.is_empty());
        assert!(storage.finish().is_err());
        let mut storage = Bounded::new(quote);
        let mut empty = Vec::new();
        storage.push(&mut empty, 1u8);
        assert!(empty.is_empty());
        assert!(storage.finish().is_err());
        let mut storage = Bounded::new(quote);
        storage.quote.message_max = CompilerMessageBytes::new(0).unwrap();
        let mut diags = storage.root(Table::Diagnostics);
        storage.diagnostic(&mut diags, Span::new(0, 0), Severity::Error, "x");
        assert!(diags.is_empty());
        assert!(storage.finish().is_err());
        let mut storage = Bounded::new(quote);
        storage.quote.messages = CompilerMessageBytes::new(0).unwrap();
        let out = storage.migrate(vec![Diagnostic::error(Span::new(0, 0), "x")]);
        assert!(out.is_empty());
        assert!(storage.finish().is_err());
    }
}
