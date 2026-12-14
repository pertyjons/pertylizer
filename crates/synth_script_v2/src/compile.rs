//! The YAMS compiler: AST → [`CompiledScript`] (+ the source-input list the
//! engine must fill each block).
//!
//! Responsibilities: name resolution in one namespace, reserved-built-in
//! shadowing checks (decision #5), arity checks, source-slot allocation,
//! duration folding, constant folding (shared with the VM via `Builtin::eval`),
//! `lag` coefficient caching (decision: precompute alpha for a constant time),
//! and the hard caps (decision #8). All errors are collected; any error → no
//! program.

use crate::ast::{
    ArrayDecl, Assign, BinaryOp, Binding, BodyStmt, DelayDecl, DelayWrite, Expr, Local, OutChannel,
    Output, ParamDecl, Program, StateDecl, UnaryOp,
};
use crate::diag::{Diagnostic, Severity};
use compiler_storage::{Bounded, Host, Storage, Table};
pub use compiler_storage::{CompilerStorageEntries, PortableCompileStorageQuote};
#[path = "compiler_storage.rs"]
mod compiler_storage;
use crate::bytecode::{
    Builtin, CompiledScript, DelayLineSpec, MAX_ARRAY_STORAGE, MAX_ARRAYS, MAX_DELAY_STORAGE,
    MAX_DELAYS, MAX_INSTRUCTIONS, MAX_LOCALS, MAX_NESTING_DEPTH, MAX_SOURCE_LEN, MAX_SOURCES,
    MAX_STACK, MAX_STATE, Op, RegOp, SCRIPT_MAX_PARAMS, safe_div,
};
use crate::lexer::DurationUnit;
use crate::parser::{parse, parse_note_portable};
use crate::portable_storage::PortableScriptStorageError;
use crate::span::Span;
use crate::symbols::{
    self, Context, FnKind, Macro, Stateful, audio_in_channel, constant_value, context_from_name,
    macro_from_name, note_field, note_input, resolve_fn,
};
use crate::unit::{AudioInputChannel, NoteField, ScriptParamDecl};
use crate::verify::{StackVerifyError, lower_to_reg_into, verify_reg_code, verify_stack};

/// One value the engine fills into a source register before evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SourceInput {
    Macro(Macro),
    Context(Context),
    /// A per-sample audio input (`in` / `in_l` / `in_r`) — audio-rate scripts
    /// only; the engine overwrites this register each sample.
    AudioIn(AudioInputChannel),
    /// An incoming-note field (`note_pitch` / `note_vel` / `note_dur` / `tick`) —
    /// `note_event` scripts only; the consumer fills it from the note event.
    NoteField(NoteField),
    /// A note-event `Value` modulation input `in1..in4` — `note_event` scripts
    /// only, indexed `0..3`.
    NoteInput(u8),
    /// A control-ports CV input `in1..in4` — the control-ports `Script` module
    /// only, indexed `0..3`. The voice fills it from the wired incoming graph
    /// connection to the matching `in{N}` port.
    ControlIn(u8),
    /// A user-declared `param` knob, read in-script by its declared name. The
    /// voice fills it from the host module's stored knob value each block.
    LocalParam(String),
    /// A module member address, e.g. `lfo-1.out`. `instance` defaults to 1.
    Module {
        module: String,
        instance: u32,
        member: String,
    },
}

/// A compiled YAMS program: the RT script plus the ordered list of inputs the
/// engine resolves and fills (index = source register).
#[derive(Debug, Clone)]
pub struct CompiledProgram {
    pub script: CompiledScript,
    pub inputs: Vec<SourceInput>,
    /// User-declared `param` knobs (empty for a program with none). Read off-thread
    /// to build descriptors and bind parameter slots.
    pub params: Vec<ScriptParamDecl>,
}

/// A native note program whose bytecode cannot be passed accidentally to the
/// Host evaluator. Construction is private to the portable compiler.
#[derive(Debug, Clone)]
#[must_use]
pub struct PortableNoteProgram(CompiledProgram);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PortableNoteEvaluationError {
    #[error("native note math requires nearest-even arithmetic with gradual underflow")]
    FloatingPointEnvironment,
}

/// Check the arithmetic precondition shared by native note preparation.
/// Refuses altered rounding or denormal modes without writing CPU registers.
/// This also permits callers without an active Script to use the same profile.
pub fn validate_portable_note_environment() -> Result<(), PortableNoteEvaluationError> {
    if portable_environment() {
        Ok(())
    } else {
        Err(PortableNoteEvaluationError::FloatingPointEnvironment)
    }
}

impl PortableNoteProgram {
    pub fn inputs(&self) -> &[SourceInput] {
        &self.0.inputs
    }
    pub fn code(&self) -> &[RegOp] {
        self.0.script.code()
    }
    pub fn constants(&self) -> &[f32] {
        self.0.script.constants()
    }

    /// Pre-lowering VM work units per evaluation (calibrated to logical stack IR
    /// + `3 * len` per `scale_snap` table).
    #[must_use]
    pub const fn vm_work_units(&self) -> u64 {
        self.0.script.admission().vm_work_units
    }

    /// Actual backing bytes of this compact native program, excluding its inline header.
    /// The private compiler checks exact code/constant grants before publication.
    pub fn retained_backing_bytes(
        &self,
    ) -> Result<crate::portable_storage::ScriptStorageBytes, PortableScriptStorageError> {
        use crate::portable_storage::bytes;
        if !self.0.params.is_empty()
            || self.0.inputs.iter().any(|input| {
                matches!(
                    input,
                    SourceInput::Module { .. } | SourceInput::LocalParam(_)
                )
            })
        {
            return Err(PortableScriptStorageError::Capacity(
                "native program owners",
            ));
        }
        bytes::<RegOp>(self.code().len())?
            .add(bytes::<f32>(self.constants().len())?)?
            .add(bytes::<SourceInput>(self.0.inputs.capacity())?)
    }

    /// Create a [`RegisterFile`](crate::eval::RegisterFile) seeded with this
    /// program's declared `state` initializers.
    #[must_use]
    pub fn new_registers(&self, voice_index: u32, global_seed: u64) -> crate::eval::RegisterFile {
        crate::eval::RegisterFile::new_for(&self.0.script, voice_index, global_seed)
    }

    /// Evaluate with the same software profile used for folding. Refuse altered
    /// rounding/denormal environments before touching the supplied registers.
    pub fn eval_note(
        &self,
        sources: &[f32],
        registers: &mut crate::eval::RegisterFile,
    ) -> Result<crate::eval::NoteOutputs, PortableNoteEvaluationError> {
        validate_portable_note_environment()?;
        Ok(self.0.script.eval_note_portable(sources, registers))
    }
}

// Runtime probes use opaque operands, so optimization cannot precompute them.
// No control-register access or unsafe code: a caller with a changed FP mode
// gets a refusal, rather than a silent cross-platform change to saved meaning.
fn portable_environment() -> bool {
    use std::hint::black_box;
    let normal = black_box(f32::MIN_POSITIVE);
    let subnormal = black_box(f32::from_bits(1));
    let half = black_box(0.5_f32);
    let one = black_box(1.0_f32);
    let half_ulp = black_box(f32::from_bits(0x3380_0000));
    (normal * half).to_bits() == 0x0040_0000
        && (subnormal * black_box(8_388_608.0_f32)).to_bits() == f32::MIN_POSITIVE.to_bits()
        && (one + half_ulp).to_bits() == 1.0_f32.to_bits()
        && (black_box(f32::from_bits(0x3f80_0001)) + half_ulp).to_bits() == 0x3f80_0002
        && (-one - half_ulp).to_bits() == (-1.0_f32).to_bits()
}

/// Compile-time options supplied by the engine.
#[derive(Debug, Clone, Copy)]
pub struct CompileOptions {
    /// Control rate in Hz — needed to precompute `lag` coefficients (a `lag`
    /// with a constant time folds its alpha here; recompile on a rate change).
    /// At audio rate this is the sample rate (used the same way for `lag`).
    pub control_rate: f32,
    /// Compile for an audio-rate script module. Enables the
    /// audio-only grammar — audio-in sources (`in`/`in_l`/`in_r`), the
    /// `first_sample` one-shot, and `out.left`/`out.right` multi-out — which are
    /// compile errors in a control-rate (Mod Matrix / Script module) script.
    pub audio_rate: bool,
    /// Compile for the `note_event` (NoteScriptTransform) dialect. Enables the
    /// note-event grammar — the note-field reads (`note_pitch`/`note_vel`/
    /// `note_dur`/`tick`) and `Value` inputs (`in1..in4`), and the `out.pitch`/
    /// `out.vel`/`out.dur`/`out.gate` field writes — which are compile errors in
    /// any other dialect. Mutually exclusive with [`Self::audio_rate`] in
    /// practice (a script targets exactly one module kind).
    pub note_event: bool,
    /// Compile for the control-ports `Script` module. Enables the numbered CV
    /// port grammar — `in1..in4` reads (as [`SourceInput::ControlIn`], distinct
    /// from the `note_event` `in1..in4`) and `out1..out4` writes — which are
    /// compile errors in any other dialect. A bare `out` still means `out1`.
    /// Mutually exclusive with [`Self::audio_rate`]/[`Self::note_event`] in
    /// practice; the Mod Matrix's control `scr` scripts leave this `false` and
    /// keep their single-`out`, no-ports contract.
    pub control_ports: bool,
}

impl Default for CompileOptions {
    fn default() -> Self {
        // 48 kHz / 64-sample blocks, control-rate (Mod Matrix `scr` script).
        Self {
            control_rate: 750.0,
            audio_rate: false,
            note_event: false,
            control_ports: false,
        }
    }
}

/// Compile YAMS source into a [`CompiledProgram`], or `None` plus diagnostics.
#[must_use]
pub fn compile(src: &str, opts: &CompileOptions) -> (Option<CompiledProgram>, Vec<Diagnostic>) {
    compile_with_note_params(src, opts, false)
}

/// Compile an audio-rate YAMS program whose effective sample rate is already
/// fixed by the caller (e.g. Core V2, which recompiles on any rate or
/// oversampling change). Constant-time `lag`/`smooth` folds its alpha using the
/// exact audio-rate arithmetic order `1.0 - exp((-1.0 / t) / effective_rate)`,
/// removing per-sample `exp()` and unnecessary `sr` source reads.
#[must_use]
pub fn compile_rate_bound_audio_with_ast(
    src: &str,
    effective_sample_rate: f32,
) -> (Option<CompiledProgram>, Program, Vec<Diagnostic>) {
    let opts = CompileOptions {
        control_rate: effective_sample_rate,
        audio_rate: true,
        ..CompileOptions::default()
    };
    let (program, diags) = parse(src);
    let mode = CompilerMode {
        note_params: false,
        portable: false,
        fixed_audio_rate: true,
        optimize: true,
    };
    match compile_parsed_opts(src, &opts, mode, &program, diags, Host) {
        Ok((compiled, diags)) => (compiled, program, diags),
        Err(error) => match error {},
    }
}

/// Compile YAMS source and return the parsed [`Program`] AST alongside the
/// compilation result, avoiding a second parse for callers that inspect spans
/// or declarations.
#[must_use]
pub fn compile_with_ast(
    src: &str,
    opts: &CompileOptions,
) -> (Option<CompiledProgram>, Program, Vec<Diagnostic>) {
    compile_with_note_params_and_ast(src, opts, false)
}

/// Compile a Note event module whose host supplies ordinary local parameter slots.
/// Legacy Note transforms keep their no-knob grammar through [`compile`].
#[must_use]
pub fn compile_note_with_params(
    src: &str,
    control_rate: f32,
) -> (Option<CompiledProgram>, Vec<Diagnostic>) {
    let opts = CompileOptions {
        control_rate,
        note_event: true,
        ..CompileOptions::default()
    };
    compile_with_note_params(src, &opts, true)
}

/// Like [`compile_note_with_params`], returning the parsed [`Program`] AST
/// alongside the compiled program to avoid re-parsing.
#[must_use]
pub fn compile_note_with_params_and_ast(
    src: &str,
    control_rate: f32,
) -> (Option<CompiledProgram>, Program, Vec<Diagnostic>) {
    let opts = CompileOptions {
        control_rate,
        note_event: true,
        ..CompileOptions::default()
    };
    compile_with_note_params_and_ast(src, &opts, true)
}

fn compile_with_note_params(
    src: &str,
    opts: &CompileOptions,
    note_params: bool,
) -> (Option<CompiledProgram>, Vec<Diagnostic>) {
    let (compiled, _, diags) = compile_with_note_params_and_ast(src, opts, note_params);
    (compiled, diags)
}

fn compile_with_note_params_and_ast(
    src: &str,
    opts: &CompileOptions,
    note_params: bool,
) -> (Option<CompiledProgram>, Program, Vec<Diagnostic>) {
    let (program, diags) = parse(src);
    let mode = CompilerMode {
        note_params,
        portable: false,
        fixed_audio_rate: false,
        optimize: true,
    };
    match compile_parsed_opts(src, opts, mode, &program, diags, Host) {
        Ok((compiled, diags)) => (compiled, program, diags),
        Err(error) => match error {},
    }
}

#[cfg(test)]
fn compile_unoptimized(
    src: &str,
    opts: &CompileOptions,
    note_params: bool,
) -> (Option<CompiledProgram>, Vec<Diagnostic>) {
    let (program, diags) = parse(src);
    let mode = CompilerMode {
        note_params,
        portable: false,
        fixed_audio_rate: false,
        optimize: false,
    };
    match compile_parsed_opts(src, opts, mode, &program, diags, Host) {
        Ok(output) => output,
        Err(error) => match error {},
    }
}

/// Compile the bounded native note transform profile with software scalar math.
/// Unlike Host compilation, parser descent is capped at 64 and every AST
/// subtree at 32 levels, including constants. No engine or parameter dialect
/// is enabled. Evaluate through [`PortableNoteProgram::eval_note`], which also
/// checks the required floating-point environment.
/// Storage failures return `Err` separately from language diagnostics.
/// Construction and retained program backings have allocation-free storage quotes.
///
/// Unversioned V2 semantic break (explicitly approved by the user on
/// 2026-12-13/14): dynamic `lag`/`smooth` (`t <= 0` -> `alpha = 1.0`) and
/// negative `slew` rates (independent non-negative clamping to `0.0`) are
/// unified with Host execution without bumping the persisted schema version.
pub fn compile_note_portable(
    src: &str,
) -> Result<(Option<PortableNoteProgram>, Vec<Diagnostic>), PortableScriptStorageError> {
    compile_note_portable_with_parser(src, parse_note_portable)
}
fn compile_note_portable_with_parser(
    src: &str,
    parse: impl FnOnce(&str) -> Result<(Program, Vec<Diagnostic>), PortableScriptStorageError>,
) -> Result<(Option<PortableNoteProgram>, Vec<Diagnostic>), PortableScriptStorageError> {
    let opts = CompileOptions {
        note_event: true,
        ..CompileOptions::default()
    };
    let quote = PortableCompileStorageQuote::for_source(src)?;
    if !portable_environment() {
        return Ok((
            None,
            compiler_storage::preflight(PortableNoteEvaluationError::FloatingPointEnvironment)?,
        ));
    }
    if src.len() > MAX_SOURCE_LEN {
        return Ok((
            None,
            compiler_storage::preflight(format_args!(
                "script is too long ({} > {MAX_SOURCE_LEN} bytes)",
                src.len()
            ))?,
        ));
    }
    let (program, diags) = parse(src)?;
    let (program, diagnostics) = compile_parsed(
        src,
        &opts,
        false,
        true,
        &program,
        diags,
        Bounded::new(quote),
    )?;
    Ok((program.map(PortableNoteProgram), diagnostics))
}

#[derive(Clone, Copy)]
struct CompilerMode {
    note_params: bool,
    portable: bool,
    fixed_audio_rate: bool,
    optimize: bool,
}

fn compile_parsed<S: Storage>(
    src: &str,
    opts: &CompileOptions,
    note_params: bool,
    portable: bool,
    program: &Program,
    diags: Vec<Diagnostic>,
    storage: S,
) -> Result<(Option<CompiledProgram>, Vec<Diagnostic>), S::Error> {
    let mode = CompilerMode {
        note_params,
        portable,
        fixed_audio_rate: false,
        optimize: !portable,
    };
    compile_parsed_opts(src, opts, mode, program, diags, storage)
}

fn compile_parsed_opts<S: Storage>(
    src: &str,
    opts: &CompileOptions,
    mode: CompilerMode,
    program: &Program,
    diags: Vec<Diagnostic>,
    storage: S,
) -> Result<(Option<CompiledProgram>, Vec<Diagnostic>), S::Error> {
    let mut compiler = Compiler::new(opts, mode, diags, storage);
    if src.len() > MAX_SOURCE_LEN {
        compiler.error(
            Span::new(0, 0),
            format_args!(
                "script is too long ({} > {MAX_SOURCE_LEN} bytes)",
                src.len()
            ),
        );
    }
    let result = compiler.run(program);
    let diags = compiler.storage.compact(compiler.diags);
    compiler.storage.finish()?;
    Ok((result, diags))
}

struct BindingEntry {
    alias: String,
    module: String,
    instance: u32,
    member: String,
}

/// A registered `arr` table: its name and where its elements live in the shared
/// constant pool (`constants[base..base+len]`).
struct ArrayEntry {
    name: String,
    base: u16,
    len: u16,
}

/// A declared `state` cell: its name and the state-register index it owns.
struct StateEntry {
    name: String,
    cell: u16,
}

struct Compiler<S: Storage> {
    control_rate: f32,
    audio_rate: bool,
    note_event: bool,
    note_params: bool,
    portable: bool,
    fixed_audio_rate: bool,
    optimize: bool,
    control_ports: bool,
    code: Vec<Op>,
    constants: Vec<f32>,
    inputs: Vec<SourceInput>,
    bindings: Vec<BindingEntry>,
    arrays: Vec<ArrayEntry>,
    states: Vec<StateEntry>,
    /// Declared `param` knobs, in source order — the runtime decls carried onto
    /// the compiled program, and the resolution table for in-script param reads.
    params: Vec<ScriptParamDecl>,
    array_storage: usize,
    locals: Vec<String>,
    /// Host-only parallel tables (empty when `!optimize`, zero portable storage):
    /// `local_consts[i]` caches a pure compile-time constant `let` binding, and
    /// `local_phys[i]` maps a runtime `let` binding to its compacted scratch slot.
    local_consts: Vec<Option<f32>>,
    local_phys: Vec<u16>,
    live_slots: [Option<usize>; MAX_LOCALS],
    /// Accounting for ops, implicit `Context::Sr`, and peak stack depth omitted
    /// by `fixed_audio_rate` specialization, so rate-bound audio compilation
    /// enforces the exact same `MAX_INSTRUCTIONS` / `MAX_SOURCES` / `MAX_STACK`
    /// admission limits as generic audio compilation (`Studio::check`,
    /// `synth_project_v2`).
    rate_bound_saved_ops: usize,
    rate_bound_omitted_sr: bool,
    rate_bound_alpha_sites: Vec<usize>,
    state_inits: [f32; MAX_STATE],
    delay_names: Vec<String>,
    delay_specs: [DelayLineSpec; MAX_DELAYS],
    delay_writes_seen: [u8; MAX_DELAYS],
    delay_storage: usize,
    next_state: u16,
    depth_error: bool,
    diags: Vec<Diagnostic>,
    storage: S,
}

impl<S: Storage> Compiler<S> {
    fn new(
        opts: &CompileOptions,
        mode: CompilerMode,
        diags: Vec<Diagnostic>,
        mut storage: S,
    ) -> Self {
        Self {
            control_rate: opts.control_rate,
            audio_rate: opts.audio_rate,
            note_event: opts.note_event,
            note_params: mode.note_params,
            portable: mode.portable,
            fixed_audio_rate: mode.fixed_audio_rate,
            optimize: mode.optimize,
            control_ports: opts.control_ports,
            code: storage.root(Table::Code),
            constants: storage.root(Table::Constants),
            inputs: storage.root(Table::Inputs),
            bindings: storage.root(Table::Bindings),
            arrays: storage.root(Table::Arrays),
            states: storage.root(Table::States),
            params: storage.root(Table::Params),
            array_storage: 0,
            locals: storage.root(Table::Locals),
            local_consts: Vec::new(),
            local_phys: Vec::new(),
            live_slots: [None; MAX_LOCALS],
            rate_bound_saved_ops: 0,
            rate_bound_omitted_sr: false,
            rate_bound_alpha_sites: Vec::new(),
            state_inits: [0.0; MAX_STATE],
            delay_names: Vec::new(),
            delay_specs: [DelayLineSpec { offset: 0, len: 0 }; MAX_DELAYS],
            delay_writes_seen: [0; MAX_DELAYS],
            delay_storage: 0,
            next_state: 0,
            depth_error: false,
            diags: storage.migrate(diags),
            storage,
        }
    }

    fn error(&mut self, span: Span, message: impl std::fmt::Display) {
        self.storage
            .diagnostic(&mut self.diags, span, Severity::Error, message);
    }

    fn warn(&mut self, span: Span, message: impl std::fmt::Display) {
        self.storage
            .diagnostic(&mut self.diags, span, Severity::Warning, message);
    }

    fn run(&mut self, program: &Program) -> Option<CompiledProgram> {
        for b in &program.bindings {
            self.register_binding(b);
        }
        // Arrays are baked into the constant pool *first* so each table occupies
        // a contiguous, never-deduplicated `constants[base..base+len]` slice that
        // `IndexConst` reads directly. Any later `emit_const` appends after them.
        for a in &program.arrays {
            self.register_array(a);
        }
        // Declared `state` cells are allocated before the body compiles, so a
        // forward read/write of `s` resolves to a stable cell index (and any
        // body `lag`/`phasor` cells are allocated after them).
        for s in &program.states {
            self.register_state(s);
        }
        // Declared `param` knobs are registered before the body so an in-script
        // read of a param name resolves to its source register.
        for p in &program.params {
            self.register_param(p);
        }
        for d in &program.delays {
            self.register_delay(d);
        }
        for (stmt_idx, stmt) in program.body.iter().enumerate() {
            match stmt {
                BodyStmt::Local(l) => self.compile_local(l, stmt_idx, program),
                BodyStmt::Assign(a) => self.compile_assign(a),
                BodyStmt::DelayWrite(w) => self.compile_delay_write(w),
            }
            if self.optimize {
                for slot in &mut self.live_slots {
                    if slot.is_some_and(|last_use| last_use <= stmt_idx) {
                        *slot = None;
                    }
                }
            }
        }
        for (idx, d) in program.delays.iter().enumerate() {
            if idx < self.delay_names.len() && self.delay_writes_seen[idx] == 0 {
                self.error(
                    d.name.span,
                    format_args!(
                        "delay line `{}` is declared but never written with `delay_write`",
                        d.name.name
                    ),
                );
            }
        }
        self.compile_outputs(&program.outputs);

        // Final caps (per-allocation caps were checked as they were hit).
        let fallback = program.outputs.first().map_or(Span::new(0, 0), |o| o.span);
        let admitted_instructions = self.code.len().saturating_add(self.rate_bound_saved_ops);
        if admitted_instructions > MAX_INSTRUCTIONS {
            self.error(
                fallback,
                format_args!(
                    "script is too complex ({admitted_instructions} > {MAX_INSTRUCTIONS} instructions)",
                ),
            );
        }
        if self.rate_bound_omitted_sr
            && !self.inputs.contains(&SourceInput::Context(Context::Sr))
            && self.inputs.len() == MAX_SOURCES
        {
            self.error(
                Span::new(0, 0),
                format_args!("too many sources (max {MAX_SOURCES})"),
            );
        }
        if !self.storage.failed() {
            let has_prior_error = self.diags.iter().any(Diagnostic::is_error);
            let has_mono = program
                .outputs
                .iter()
                .any(|o| o.channel == OutChannel::Mono);
            let expected_final = (!has_prior_error).then_some(usize::from(has_mono));
            match verify_stack(&self.code, expected_final) {
                Ok(_) => {
                    if !self.rate_bound_alpha_sites.is_empty()
                        && let Some(depth) = generic_rate_bound_stack_overflow(
                            &self.code,
                            &self.rate_bound_alpha_sites,
                        )
                    {
                        self.error(
                            fallback,
                            format_args!(
                                "script exceeds evaluation stack depth ({depth} > {MAX_STACK})"
                            ),
                        );
                    }
                }
                Err(StackVerifyError::Overflow { depth, limit }) => {
                    self.error(
                        fallback,
                        format_args!("script exceeds evaluation stack depth ({depth} > {limit})"),
                    );
                }
                Err(err) if !has_prior_error => {
                    self.error(fallback, err);
                }
                Err(_) => {}
            }
        }

        if self.storage.failed() || self.diags.iter().any(Diagnostic::is_error) {
            return None;
        }
        let mut reg_code = self.storage.root(Table::RegCode);
        let lowered = lower_to_reg_into(
            &self.code,
            &self.constants,
            crate::bytecode::RegLayout {
                source_count: self.inputs.len() as u16,
                state_count: self.next_state,
                delay_count: self.delay_names.len() as u8,
                scalar_const_base: self.array_storage as u16,
                ..crate::bytecode::RegLayout::default()
            },
            |op| self.storage.push(&mut reg_code, op),
        );
        if self.storage.failed() {
            return None;
        }
        let (layout, mut admission) = match lowered {
            Ok(pair) => pair,
            Err(err) => {
                self.error(fallback, err);
                return None;
            }
        };
        if let Err(err) = verify_reg_code(&reg_code, layout, self.constants.len()) {
            self.error(fallback, err);
            return None;
        }
        admission.logical_instructions = u16::try_from(admitted_instructions).unwrap_or(u16::MAX);
        Some(CompiledProgram {
            script: CompiledScript::from_reg_parts(
                self.storage.compact(reg_code),
                self.storage.compact(std::mem::take(&mut self.constants)),
                layout,
            )
            .with_admission(admission)
            .with_state_inits(self.state_inits)
            .with_delays(self.delay_specs, self.delay_names.len() as u8),
            inputs: self.storage.compact(std::mem::take(&mut self.inputs)),
            params: std::mem::take(&mut self.params),
        })
    }

    // ---- statements -------------------------------------------------------

    fn name_taken(&self, name: &str) -> bool {
        self.bindings.iter().any(|b| b.alias == name)
            || self.arrays.iter().any(|a| a.name == name)
            || self.states.iter().any(|s| s.name == name)
            || self.locals.iter().any(|l| l == name)
            || self.params.iter().any(|p| p.name == name)
            || self.delay_names.iter().any(|d| d == name)
    }

    /// Emit a diagnostic if `name` shadows a built-in or collides with an
    /// existing declaration. The single guard shared by every declaration site
    /// (`src` / `arr` / `state` / `let` / `delay`), so the rules and wording stay in lockstep.
    fn check_unique_name(&mut self, name: &str, span: Span) {
        if symbols::is_reserved(name)
            || (self.note_event && symbols::is_note_event_reserved(name))
            || (self.control_ports && control_ports_reserves(name))
        {
            self.error(span, format_args!("cannot shadow built-in `{name}`"));
        } else if self.name_taken(name) {
            self.error(span, format_args!("duplicate name `{name}`"));
        }
    }

    /// Register a `state s = <const>` declaration: allocate one persistent cell,
    /// record `name → cell`, and store its finite compile-time constant initializer.
    fn register_state(&mut self, s: &StateDecl) {
        let name = &s.name.name;
        self.check_unique_name(name, s.name.span);
        let init_val = match self.const_eval(&s.init) {
            Some(v) if v.is_finite() => v,
            Some(_) => {
                self.error(
                    s.init.span(),
                    "state initializer must be a finite compile-time constant",
                );
                0.0
            }
            None => {
                self.error(s.init.span(), "state initializer must be a constant");
                0.0
            }
        };
        let cell = self.alloc_state(1, s.span);
        if let Some(slot) = self.state_inits.get_mut(cell as usize) {
            *slot = init_val;
        }
        let value = StateEntry {
            name: self.storage.text(name),
            cell,
        };
        self.storage.push(&mut self.states, value);
    }

    /// Register a `delay <name>[<len>]` declaration (AudioScript only).
    fn register_delay(&mut self, d: &DelayDecl) {
        let name = &d.name.name;
        if !self.audio_rate {
            self.error(
                d.span,
                "`delay` declarations are only available in audio-rate scripts",
            );
            return;
        }
        self.check_unique_name(name, d.name.span);
        let len = match self.const_eval(&d.len) {
            Some(v)
                if v.is_finite()
                    && v >= 1.0
                    && v <= (MAX_DELAY_STORAGE as f32)
                    && (v - v.floor()).abs() < f32::EPSILON =>
            {
                v as usize
            }
            _ => {
                self.error(
                    d.len.span(),
                    format_args!(
                        "delay length must be a positive integer constant (1..={MAX_DELAY_STORAGE})"
                    ),
                );
                return;
            }
        };
        if self.delay_names.len() >= MAX_DELAYS {
            self.error(
                d.span,
                format_args!("too many delay lines (max {MAX_DELAYS})"),
            );
            return;
        }
        let next_total = self.delay_storage.saturating_add(len);
        if next_total > MAX_DELAY_STORAGE {
            self.error(
                d.span,
                format_args!("delay storage exceeds limit (max {MAX_DELAY_STORAGE} samples)"),
            );
            return;
        }
        let idx = self.delay_names.len();
        self.delay_specs[idx] = DelayLineSpec {
            offset: self.delay_storage as u32,
            len: len as u32,
        };
        self.delay_storage = next_total;
        self.delay_names.push(self.storage.text(name));
    }

    fn find_delay(&self, name: &str) -> Option<usize> {
        self.delay_names.iter().position(|d| d == name)
    }

    fn compile_delay_write(&mut self, w: &DelayWrite) {
        let Some(idx) = self.find_delay(&w.name.name) else {
            self.error(
                w.name.span,
                format_args!("`{}` is not a declared delay line", w.name.name),
            );
            self.compile_expr(&w.expr, 0);
            return;
        };
        if self.delay_writes_seen[idx] > 0 {
            self.error(
                w.span,
                format_args!(
                    "delay line `{}` may only be written once per sample",
                    w.name.name
                ),
            );
        }
        self.delay_writes_seen[idx] = self.delay_writes_seen[idx].saturating_add(1);
        self.compile_expr(&w.expr, 0);
        self.storage.push(&mut self.code, Op::DelayWrite(idx as u8));
    }

    /// Register a `param <name> = <default> [ [min, max] ] [ "label" ] [ "tooltip" ]`
    /// knob. Script / AudioScript modules only — a control-rate Mod Matrix `scr`
    /// script has no knobs. The default and optional range bounds must const-fold.
    fn register_param(&mut self, p: &ParamDecl) {
        let name = &p.name.name;
        // Dialect gate: knobs belong to the two script *modules*, not the Mod Matrix.
        if !self.control_ports && !self.audio_rate && !self.note_params {
            self.error(
                p.name.span,
                "`param` knobs are only available in a Script or AudioScript program",
            );
            return;
        }
        self.check_unique_name(name, p.name.span);
        if self.params.len() >= SCRIPT_MAX_PARAMS {
            self.error(
                p.span,
                format_args!("too many params (max {SCRIPT_MAX_PARAMS})"),
            );
            return;
        }
        // The default (and optional range bounds) must fold to constants.
        let Some(default) = self.const_eval(&p.default) else {
            self.error(p.default.span(), "param default must be a constant");
            return;
        };
        let (min, max) = match &p.range {
            Some((lo, hi)) => match (self.const_eval(lo), self.const_eval(hi)) {
                (Some(lo), Some(hi)) => (lo, hi),
                _ => {
                    self.error(p.span, "param range bounds must be constants");
                    return;
                }
            },
            None => (0.0, 1.0),
        };
        let value = ScriptParamDecl {
            name: self.storage.text(name),
            default,
            min,
            max,
            label: p.label.as_deref().map(|s| self.storage.text(s)),
            tooltip: p.tooltip.as_deref().map(|s| self.storage.text(s)),
            unit: p.unit,
        };
        self.storage.push(&mut self.params, value);
    }

    fn register_binding(&mut self, b: &Binding) {
        let name = &b.alias.name;
        self.check_unique_name(name, b.alias.span);
        if self.note_event {
            // A note-event script transforms one note event; it has no module
            // graph to sample, so a `src x = module.member` binding would read 0
            // at runtime. Reject it at the source rather than silently zero it.
            self.error(
                b.alias.span,
                "module references are not available in a note-event script",
            );
            return;
        }
        let value = BindingEntry {
            alias: self.storage.text(name),
            module: self.storage.text(&b.address.module),
            instance: b.address.instance.unwrap_or(1),
            member: self.storage.text(&b.address.member),
        };
        self.storage.push(&mut self.bindings, value);
    }

    fn register_array(&mut self, a: &ArrayDecl) {
        let name = &a.name.name;
        self.check_unique_name(name, a.name.span);
        if a.elements.is_empty() {
            self.error(
                a.span,
                format_args!("array `{name}` must have at least one element"),
            );
            return;
        }
        if self.arrays.len() >= MAX_ARRAYS {
            self.error(a.span, format_args!("too many arrays (max {MAX_ARRAYS})"));
        }
        // Fold each element to a constant and bake it contiguously into the pool.
        let base = self.constants.len() as u16;
        for el in &a.elements {
            let Some(v) = self.const_eval(el) else {
                self.error(el.span(), "array elements must be constant");
                self.storage.push(&mut self.constants, 0.0);
                continue;
            };
            self.storage.push(&mut self.constants, v);
        }
        let len = a.elements.len();
        self.array_storage += len;
        if self.array_storage > MAX_ARRAY_STORAGE {
            self.error(
                a.span,
                format_args!("array storage exceeds {MAX_ARRAY_STORAGE} elements"),
            );
        }
        let value = ArrayEntry {
            name: self.storage.text(name),
            base,
            len: len as u16,
        };
        self.storage.push(&mut self.arrays, value);
    }

    fn compile_local(&mut self, l: &Local, stmt_idx: usize, program: &Program) {
        let name = &l.name.name;
        self.check_unique_name(name, l.name.span);
        if self.optimize {
            if let Some(v) = self.const_eval(&l.expr) {
                // Pure compile-time constant `let`: propagate directly to reads
                // (preserving exact `f32` bits including `-0.0`) without
                // allocating a physical local slot or emitting StoreLocal.
                self.local_consts.push(Some(v));
                self.local_phys.push(0);
                let owned = self.storage.text(name);
                self.storage.push(&mut self.locals, owned);
                if self.locals.len() > MAX_LOCALS {
                    self.error(l.span, format_args!("too many locals (max {MAX_LOCALS})"));
                }
                return;
            }
            self.compile_expr(&l.expr, 0);
            let last_use = local_last_use(name, stmt_idx, program);
            let phys = self
                .live_slots
                .iter()
                .position(Option::is_none)
                .unwrap_or(self.locals.len()) as u16;
            if let Some(entry) = self.live_slots.get_mut(usize::from(phys)) {
                *entry = Some(last_use);
            }
            self.storage.push(&mut self.code, Op::StoreLocal(phys));
            self.local_consts.push(None);
            self.local_phys.push(phys);
            let owned = self.storage.text(name);
            self.storage.push(&mut self.locals, owned);
            if self.locals.len() > MAX_LOCALS {
                self.error(l.span, format_args!("too many locals (max {MAX_LOCALS})"));
            }
            return;
        }
        self.compile_expr(&l.expr, 0);
        let slot = self.locals.len() as u16;
        self.storage.push(&mut self.code, Op::StoreLocal(slot));
        let name = self.storage.text(name);
        self.storage.push(&mut self.locals, name);
        if self.locals.len() > MAX_LOCALS {
            self.error(l.span, format_args!("too many locals (max {MAX_LOCALS})"));
        }
    }

    /// Compile a `state`-cell assignment `s = expr` → evaluate the expression and
    /// pop it into the cell (`Op::StoreState`). Stack-neutral, like `let`. Only a
    /// declared `state` name is assignable.
    fn compile_assign(&mut self, a: &Assign) {
        let name = &a.name.name;
        let Some(cell) = self.states.iter().find(|s| s.name == *name).map(|s| s.cell) else {
            if symbols::is_reserved(name)
                || (self.note_event && symbols::is_note_event_reserved(name))
                || (self.control_ports && control_ports_reserves(name))
            {
                self.error(
                    a.name.span,
                    format_args!("cannot assign to built-in `{name}`"),
                );
            } else if self.name_taken(name) {
                self.error(
                    a.name.span,
                    format_args!(
                        "`{name}` is not a `state` cell; only `state` cells can be assigned"
                    ),
                );
            } else {
                self.error(
                    a.name.span,
                    format_args!(
                        "assignment to undeclared `{name}`; declare it with `state {name} = 0`"
                    ),
                );
            }
            // Still compile the RHS so nested errors in it are reported; the
            // emitted code is discarded (an error path never yields a program).
            self.compile_expr(&a.expr, 0);
            return;
        };
        self.compile_expr(&a.expr, 0);
        self.storage.push(&mut self.code, Op::StoreState(cell));
    }

    /// Compile the program's output statement(s), validating the channel mix.
    ///
    /// Control-rate: exactly one mono `out` (a channel output or a second `out`
    /// is an error). Audio-rate: either one mono `out` (the
    /// [`eval_block`](crate::CompiledScript::eval_block) fallback duplicates it to both channels) or up
    /// to two channel outputs `out.left`/`out.right` (no duplicate channel, not
    /// mixed with a mono `out`). `note_event`: one or more of `out.pitch`/
    /// `out.vel`/`out.dur`/`out.gate` (no mono, no stereo). A mono `out` leaves
    /// its value on the value stack; every other output emits `Op::StoreOut`
    /// into its slot (`0..3`).
    fn compile_outputs(&mut self, outputs: &[Output]) {
        self.validate_output_channels(outputs);
        for o in outputs {
            self.compile_expr(&o.expr, 0);
            match o.channel {
                // A bare `out` leaves its value on the stack (the VM reads the top
                // as the mono result and duplicates it to both channels).
                OutChannel::Mono => {}
                // Audio left / note pitch share output slot 0; right / vel slot 1.
                // A script is a single dialect, so the slot is unambiguous.
                OutChannel::Left | OutChannel::Pitch => {
                    self.storage.push(&mut self.code, Op::StoreOut(0))
                }
                OutChannel::Right | OutChannel::Vel => {
                    self.storage.push(&mut self.code, Op::StoreOut(1))
                }
                OutChannel::Dur => self.storage.push(&mut self.code, Op::StoreOut(2)),
                OutChannel::Gate => self.storage.push(&mut self.code, Op::StoreOut(3)),
                // Numbered CV output `out1..out4` → slot `0..3`.
                OutChannel::Out(slot) => self.storage.push(&mut self.code, Op::StoreOut(slot)),
            }
        }
    }

    /// Validate the set of output statements for the active dialect, emitting a
    /// diagnostic per violation (the emission itself stays simple).
    fn validate_output_channels(&mut self, outputs: &[Output]) {
        // Reject any output member that does not belong to the active dialect.
        for o in outputs {
            if !self.channel_allowed(o.channel) {
                self.error(o.span, channel_reject_msg(o.channel));
            }
        }
        // Audio-rate: a mono `out` and a stereo channel `out` cannot be mixed.
        if self.audio_rate
            && outputs.iter().any(|o| o.channel == OutChannel::Mono)
            && let Some(o) = outputs
                .iter()
                .find(|o| matches!(o.channel, OutChannel::Left | OutChannel::Right))
        {
            self.error(
                o.span,
                "use a single `out` OR `out.left`/`out.right`, not both",
            );
        }
        // Control-ports: a bare `out` is sugar for `out1`, so both target slot 0 —
        // writing both is a duplicate (the second would silently win).
        if self.control_ports
            && outputs.iter().any(|o| o.channel == OutChannel::Mono)
            && let Some(o) = outputs.iter().find(|o| o.channel == OutChannel::Out(0))
        {
            self.error(
                o.span,
                "use `out` OR `out1` (they are the same port), not both",
            );
        }
        // Each channel may appear at most once (a later one would silently win).
        for (channel, label) in [
            (OutChannel::Mono, "out"),
            (OutChannel::Left, "out.left"),
            (OutChannel::Right, "out.right"),
            (OutChannel::Pitch, "out.pitch"),
            (OutChannel::Vel, "out.vel"),
            (OutChannel::Dur, "out.dur"),
            (OutChannel::Gate, "out.gate"),
            (OutChannel::Out(0), "out1"),
            (OutChannel::Out(1), "out2"),
            (OutChannel::Out(2), "out3"),
            (OutChannel::Out(3), "out4"),
        ] {
            self.dup_channel_error(outputs, channel, label);
        }
    }

    /// Whether an output member is legal in the active dialect. A bare mono `out`
    /// is the control/audio result but is *not* a `note_event` output (that
    /// dialect must name a field); stereo channels are audio-only; note fields
    /// are `note_event`-only.
    fn channel_allowed(&self, channel: OutChannel) -> bool {
        match channel {
            OutChannel::Mono => !self.note_event,
            OutChannel::Left | OutChannel::Right => self.audio_rate,
            OutChannel::Pitch | OutChannel::Vel | OutChannel::Dur | OutChannel::Gate => {
                self.note_event
            }
            OutChannel::Out(_) => self.control_ports,
        }
    }

    /// Report the second (and later) occurrence of a duplicated output channel.
    fn dup_channel_error(&mut self, outputs: &[Output], channel: OutChannel, label: &str) {
        for o in outputs.iter().filter(|o| o.channel == channel).skip(1) {
            self.error(o.span, format_args!("duplicate `{label}`"));
        }
    }

    // ---- expressions ------------------------------------------------------

    fn compile_expr(&mut self, e: &Expr, depth: usize) {
        if self.storage.failed() {
            return;
        }
        if depth > MAX_NESTING_DEPTH {
            if !self.depth_error {
                self.error(
                    e.span(),
                    format_args!("expression nesting too deep (max {MAX_NESTING_DEPTH})"),
                );
                self.depth_error = true;
            }
            self.emit_const(0.0);
            return;
        }
        if let Some(v) = self.const_eval(e) {
            self.emit_const(v);
            return;
        }
        match e {
            Expr::Var { name, span } => self.resolve_var(name, *span),
            Expr::Unary { op, rhs, .. } => {
                self.compile_expr(rhs, depth + 1);
                self.storage.push(
                    &mut self.code,
                    match op {
                        UnaryOp::Neg => Op::Neg,
                        UnaryOp::Not => Op::Not,
                    },
                );
            }
            Expr::Binary { op, lhs, rhs, .. } => {
                self.compile_expr(lhs, depth + 1);
                self.compile_expr(rhs, depth + 1);
                self.storage.push(&mut self.code, binary_op(*op));
            }
            Expr::Ternary {
                cond, then, els, ..
            } => {
                self.compile_expr(cond, depth + 1);
                self.compile_expr(then, depth + 1);
                self.compile_expr(els, depth + 1);
                self.storage.push(&mut self.code, Op::Select);
            }
            Expr::Call { name, args, span } => self.compile_call(name, args, *span, depth),
            Expr::Index { name, index, span } => self.compile_index(name, index, *span, depth),
            // Number is always constant (handled above); Error was already
            // reported by the parser. Emit 0 to keep the stack balanced.
            Expr::Number { value, unit, .. } => self.emit_const(fold_duration(*value, *unit)),
            Expr::Error { .. } => self.emit_const(0.0),
        }
    }

    fn resolve_var(&mut self, name: &str, span: Span) {
        if let Some(idx) = self.locals.iter().position(|n| n == name) {
            if self.optimize {
                if let Some(Some(v)) = self.local_consts.get(idx).copied() {
                    self.emit_const(v);
                    return;
                }
                let phys = self.local_phys.get(idx).copied().unwrap_or(idx as u16);
                self.storage.push(&mut self.code, Op::LoadLocal(phys));
                return;
            }
            self.storage.push(&mut self.code, Op::LoadLocal(idx as u16));
            return;
        }
        // A bare `state` name reads the cell's current value (`Op::LoadState`).
        if let Some(cell) = self.states.iter().find(|s| s.name == name).map(|s| s.cell) {
            self.storage.push(&mut self.code, Op::LoadState(cell));
            return;
        }
        if self.find_delay(name).is_some() {
            self.error(
                span,
                format_args!(
                    "delay line `{name}` cannot be used as a scalar value (use `delay_read` / `delay_write`)"
                ),
            );
            self.emit_const(0.0);
            return;
        }
        if let Some(b) = self.bindings.iter().find(|b| b.alias == name) {
            let input = SourceInput::Module {
                module: self.storage.text(&b.module),
                instance: b.instance,
                member: self.storage.text(&b.member),
            };
            self.push_source(input);
            return;
        }
        // A declared `param` knob reads its own source register (the voice fills
        // it from the host module's stored knob value each block).
        if self.params.iter().any(|p| p.name == name) {
            let param_name = self.storage.text(name);
            self.push_source(SourceInput::LocalParam(param_name));
            return;
        }
        if let Some(m) = macro_from_name(name) {
            // Macros and context vars are engine-graph modulation sources with no
            // meaning inside a per-event note script — reject rather than resolve
            // to a runtime 0 (the `note_event` mirror of the audio-only gate).
            if self.note_event {
                self.reject_in_note_event(name, span);
            } else {
                self.push_source(SourceInput::Macro(m));
            }
            return;
        }
        if let Some(ctx) = context_from_name(name) {
            if self.note_event {
                self.reject_in_note_event(name, span);
            } else {
                self.push_source(SourceInput::Context(ctx));
            }
            return;
        }
        // Audio-only identifiers (`in`/`in_l`/`in_r`, `first_sample`) resolve only
        // in an audio-rate script; in a control-rate one they are reserved but
        // produce a clear error rather than a confusing "unknown identifier".
        if let Some(ch) = audio_in_channel(name) {
            self.resolve_audio_only(name, span, SourceInput::AudioIn(ch));
            return;
        }
        if name == "first_sample" {
            self.resolve_audio_only(name, span, SourceInput::Context(Context::FirstSample));
            return;
        }
        // Note-event identifiers (`note_pitch`/…, `in1..in4`) resolve only in a
        // `note_event` script; reserved-but-erroring elsewhere (like the audio ones).
        if let Some(field) = note_field(name) {
            self.resolve_note_only(name, span, SourceInput::NoteField(field));
            return;
        }
        if let Some(idx) = note_input(name) {
            // `in1..in4` names both a note-event `Value` input and a control-ports
            // CV input; the active dialect decides which (or neither).
            if self.control_ports {
                self.push_source(SourceInput::ControlIn(idx));
            } else if self.note_event {
                self.push_source(SourceInput::NoteInput(idx));
            } else {
                self.error(
                    span,
                    format_args!(
                        "`{name}` is only available in a note-event or control-ports script"
                    ),
                );
                self.emit_const(0.0);
            }
            return;
        }
        // A numbered CV input past the 4-port ceiling in a control-ports script
        // (`in5`, `in0`) gets a clear ceiling error instead of "unknown identifier".
        if self.control_ports && matches!(symbols::input_port_index(name), Some(Err(()))) {
            self.error(span, "only in1..in4 are available (max 4 CV inputs)");
            self.emit_const(0.0);
            return;
        }
        if self.arrays.iter().any(|a| a.name == name) {
            self.error(
                span,
                format_args!(
                    "arrays cannot be used directly in arithmetic; index it with `{name}[i]`"
                ),
            );
            self.emit_const(0.0);
            return;
        }
        self.error(span, format_args!("unknown identifier `{name}`"));
        self.emit_const(0.0);
    }

    /// Resolve an audio-only identifier, gating it behind `audio_rate`: push its
    /// source register in an audio-rate script, or emit a clear error (and a
    /// placeholder `0`) in a control-rate one. Shared by the audio-in and
    /// `first_sample` resolution paths.
    fn resolve_audio_only(&mut self, name: &str, span: Span, src: SourceInput) {
        if self.audio_rate {
            self.push_source(src);
        } else {
            self.error(
                span,
                format_args!("`{name}` is only available in an audio-rate script"),
            );
            self.emit_const(0.0);
        }
    }

    /// Resolve a note-event-only identifier, gating it behind `note_event`: push
    /// its source register in a `note_event` script, or emit a clear error (and a
    /// placeholder `0`) in any other dialect. Shared by the note-field and
    /// `in1..in4` resolution paths (the `note_event` mirror of
    /// [`resolve_audio_only`](Self::resolve_audio_only)).
    fn resolve_note_only(&mut self, name: &str, span: Span, src: SourceInput) {
        if self.note_event {
            self.push_source(src);
        } else {
            self.error(
                span,
                format_args!("`{name}` is only available in a note-event script"),
            );
            self.emit_const(0.0);
        }
    }

    /// Reject an engine-graph modulation source (macro / context var) used inside
    /// a `note_event` script, where it has no meaning and would otherwise resolve
    /// to a runtime `0` with a green "compiled" status. Emits a placeholder `0`.
    fn reject_in_note_event(&mut self, name: &str, span: Span) {
        self.error(
            span,
            format_args!("`{name}` is not available in a note-event script"),
        );
        self.emit_const(0.0);
    }

    /// Resolve an array name to its `(base, len)` in the constant pool, if any.
    fn find_array(&self, name: &str) -> Option<(u16, u16)> {
        self.arrays
            .iter()
            .find(|a| a.name == name)
            .map(|a| (a.base, a.len))
    }

    fn compile_index(&mut self, name: &str, index: &Expr, span: Span, depth: usize) {
        let Some((base, len)) = self.find_array(name) else {
            if self.name_taken(name)
                || macro_from_name(name).is_some()
                || context_from_name(name).is_some()
            {
                self.error(span, format_args!("`{name}` is not an array"));
            } else {
                self.error(span, format_args!("unknown identifier `{name}`"));
            }
            self.emit_const(0.0);
            return;
        };
        // Warn on a provably-constant out-of-bounds index. The runtime floors
        // then clamps (`IndexConst`), so this is never an error — the read is
        // safe — but a literal/folded index outside `0..=len-1` is almost always
        // an author mistake. Only indices `const_eval` can fold are checked here;
        // `len(t)`, sources, and other dynamic indices fall back to the safe
        // runtime clamp.
        if let Some(i) = self.const_eval(index).map(f32::floor)
            && (i < 0.0 || i >= f32::from(len))
        {
            let last = len.saturating_sub(1);
            self.warn(
                span,
                format_args!(
                    "array index {i} is out of bounds for `{name}` (length {len}, valid 0..={last}); it clamps to the nearest element at runtime"
                ),
            );
        }
        self.compile_expr(index, depth + 1);
        self.storage
            .push(&mut self.code, Op::IndexConst { base, len });
    }

    fn compile_call(&mut self, name: &str, args: &[Expr], span: Span, depth: usize) {
        // `len(arr)` is not a stack-argument builtin — it folds to a compile-time
        // constant (the array's element count), so it is handled before the
        // normal function table (an array name is never a stack value).
        if name == "len" {
            self.compile_len(args, span);
            return;
        }
        // `table_lin`/`scale_snap` take an array argument that is never a stack
        // value, so they lower to dedicated opcodes carrying the array's pool
        // location — handled before the normal stack-argument function table.
        if name == "table_lin" {
            self.compile_array_fn(name, args, span, depth, 0, |base, len| Op::TableLin {
                base,
                len,
            });
            return;
        }
        if name == "table_wrap" {
            self.compile_array_fn(name, args, span, depth, 0, |base, len| Op::TableWrap {
                base,
                len,
            });
            return;
        }
        if name == "scale_snap" {
            self.compile_array_fn(name, args, span, depth, 1, |base, len| Op::ScaleSnap {
                base,
                len,
            });
            return;
        }
        if name == "delay_read" {
            self.compile_delay_read(args, span, depth);
            return;
        }
        if name == "delay_write" {
            self.error(
                span,
                "`delay_write` is a statement, not an expression (write `delay_write(d, expr)` on its own line)",
            );
            for arg in args {
                self.compile_expr(arg, depth + 1);
            }
            self.emit_const(0.0);
            return;
        }
        let Some(spec) = resolve_fn(name) else {
            self.error(span, format_args!("unknown function `{name}`"));
            self.emit_const(0.0);
            return;
        };
        let n = args.len();
        let arity_ok = n >= spec.min_arity && n <= spec.max_arity
            // `rand` accepts 0 or 2, never 1.
            && !(matches!(spec.kind, FnKind::Stateful(Stateful::Rand)) && n == 1);
        if !arity_ok {
            self.error(span, format_args!("wrong number of arguments to `{name}`"));
            for arg in args {
                self.compile_expr(arg, depth + 1);
            }
            self.emit_const(0.0);
            return;
        }
        match spec.kind {
            FnKind::Stateless(builtin) => {
                for arg in args {
                    self.compile_expr(arg, depth + 1);
                }
                self.storage.push(&mut self.code, Op::Call(builtin));
            }
            FnKind::Stateful(kind) => self.compile_stateful(kind, args, span, depth),
        }
    }

    /// Compile `len(arr)` → a constant equal to the array's element count. The
    /// sole argument must be a bare array name (arrays are not stack values).
    fn compile_len(&mut self, args: &[Expr], span: Span) {
        if args.len() != 1 {
            self.error(span, "wrong number of arguments to `len`");
            self.emit_const(0.0);
            return;
        }
        if let Expr::Var { name, .. } = &args[0]
            && let Some((_, len)) = self.find_array(name)
        {
            self.emit_const(f32::from(len));
            return;
        }
        self.error(
            args[0].span(),
            "expected an array name as the argument to `len`",
        );
        self.emit_const(0.0);
    }

    /// Compile an array-taking builtin (`table_lin`, `scale_snap`) to its
    /// dedicated opcode. `arr_arg` is the index of the array-name argument; the
    /// other argument is the numeric operand pushed onto the stack. The opcode
    /// (built by `make_op` from the resolved `base`/`len`) reads the table
    /// directly from the constant pool — the array is never a stack value.
    fn compile_array_fn(
        &mut self,
        name: &str,
        args: &[Expr],
        span: Span,
        depth: usize,
        arr_arg: usize,
        make_op: impl Fn(u16, u16) -> Op,
    ) {
        if args.len() != 2 {
            self.error(span, format_args!("wrong number of arguments to `{name}`"));
            for arg in args {
                self.compile_expr(arg, depth + 1);
            }
            self.emit_const(0.0);
            return;
        }
        let val_arg = 1 - arr_arg;
        let Expr::Var { name: arr_name, .. } = &args[arr_arg] else {
            self.error(
                args[arr_arg].span(),
                format_args!("`{name}` expects an array name as argument {}", arr_arg + 1),
            );
            self.compile_expr(&args[val_arg], depth + 1);
            self.emit_const(0.0);
            return;
        };
        let Some((base, len)) = self.find_array(arr_name) else {
            self.error(
                args[arr_arg].span(),
                format_args!("`{arr_name}` is not an array"),
            );
            self.compile_expr(&args[val_arg], depth + 1);
            self.emit_const(0.0);
            return;
        };
        self.compile_expr(&args[val_arg], depth + 1);
        self.storage.push(&mut self.code, make_op(base, len));
    }

    fn compile_delay_read(&mut self, args: &[Expr], span: Span, depth: usize) {
        if !self.audio_rate {
            self.error(span, "`delay_read` is only available in audio-rate scripts");
            self.emit_const(0.0);
            return;
        }
        if args.len() != 2 {
            self.error(span, "wrong number of arguments to `delay_read`");
            self.emit_const(0.0);
            return;
        }
        let Expr::Var {
            name: delay_name,
            span: name_span,
        } = &args[0]
        else {
            self.error(
                args[0].span(),
                "`delay_read` expects a delay line name as argument 1",
            );
            self.compile_expr(&args[1], depth + 1);
            self.emit_const(0.0);
            return;
        };
        let Some(idx) = self.find_delay(delay_name) else {
            self.error(
                *name_span,
                format_args!("`{delay_name}` is not a declared delay line"),
            );
            self.compile_expr(&args[1], depth + 1);
            self.emit_const(0.0);
            return;
        };
        self.compile_expr(&args[1], depth + 1);
        self.storage.push(&mut self.code, Op::DelayRead(idx as u8));
    }

    fn compile_stateful(&mut self, kind: Stateful, args: &[Expr], span: Span, depth: usize) {
        let cells = if kind == Stateful::Pulse && self.note_event {
            0
        } else {
            kind.state_cells(args.len())
        };
        let base = if cells > 0 {
            self.alloc_state(cells, span)
        } else {
            0
        };
        let d = depth + 1;
        match kind {
            Stateful::Lag => {
                self.compile_expr(&args[0], d); // x
                self.emit_lag_alpha(&args[1], d);
                self.storage.push(&mut self.code, Op::Lag(base));
            }
            Stateful::Slew => {
                self.compile_expr(&args[0], d);
                self.compile_expr(&args[1], d);
                self.compile_expr(&args[2], d);
                self.storage.push(&mut self.code, Op::Slew(base));
            }
            Stateful::Sah => {
                self.compile_expr(&args[0], d);
                self.compile_expr(&args[1], d);
                self.storage.push(&mut self.code, Op::Sah(base));
            }
            Stateful::Accum => {
                self.compile_expr(&args[0], d);
                if args.len() == 2 {
                    self.compile_expr(&args[1], d); // reset
                    self.storage.push(&mut self.code, Op::AccumReset(base));
                } else {
                    self.storage.push(&mut self.code, Op::Accum(base));
                }
            }
            Stateful::Delta => {
                self.compile_expr(&args[0], d);
                self.storage.push(&mut self.code, Op::Delta(base));
            }
            Stateful::Phasor => {
                self.compile_expr(&args[0], d); // rate
                if args.len() == 2 {
                    self.compile_expr(&args[1], d); // sync
                    self.storage.push(&mut self.code, Op::PhasorSync(base));
                } else {
                    self.storage.push(&mut self.code, Op::Phasor(base));
                }
            }
            Stateful::Edge => {
                self.compile_expr(&args[0], d);
                self.storage.push(&mut self.code, Op::Edge(base));
            }
            Stateful::Counter => {
                self.compile_expr(&args[0], d);
                self.storage.push(&mut self.code, Op::Counter(base));
            }
            Stateful::Rand => {
                if args.len() == 2 {
                    self.compile_expr(&args[0], d);
                    self.compile_expr(&args[1], d);
                } else {
                    self.emit_const(0.0);
                    self.emit_const(1.0);
                }
                self.storage.push(&mut self.code, Op::Rand);
            }
            Stateful::White => {
                self.emit_const(-1.0);
                self.emit_const(1.0);
                self.storage.push(&mut self.code, Op::Rand);
            }
            Stateful::RandSmooth => {
                self.compile_expr(&args[0], d); // rate
                self.storage.push(&mut self.code, Op::RandSmooth(base));
            }
            Stateful::Pulse => {
                // `pulse(div)` accepts any positive divisor (including 1, 0.5,
                // 0.25, 1/3, and dynamic divisors). Reject constant div <= 0.
                if let Some(v) = const_eval(&args[0], self.portable)
                    && (!v.is_finite() || v <= 0.0)
                {
                    self.error(
                        span,
                        "pulse(div) needs a positive divisor (e.g. pulse(4), pulse(0.5))",
                    );
                }
                self.push_source(SourceInput::Context(Context::Beat));
                self.compile_expr(&args[0], d); // div
                if self.note_event {
                    self.storage.push(&mut self.code, Op::PulseNote);
                } else {
                    self.storage.push(&mut self.code, Op::Pulse(base));
                }
            }
            Stateful::Z1 => {
                if self.note_event {
                    self.error(span, "`z1`/`prev` is not available in note-event scripts");
                }
                self.compile_expr(&args[0], d);
                self.storage.push(&mut self.code, Op::Z1(base));
            }
            Stateful::DcBlock => {
                if !self.audio_rate {
                    self.error(span, "`dc_block` is only available in audio-rate scripts");
                }
                self.compile_expr(&args[0], d);
                if self.fixed_audio_rate {
                    let r = if self.control_rate > 0.0 {
                        (-core::f32::consts::TAU * 10.0 / self.control_rate)
                            .exp()
                            .clamp(0.0, 0.9999)
                    } else {
                        0.0
                    };
                    let coeff_idx = self.intern_const(r);
                    self.storage.push(
                        &mut self.code,
                        Op::DcBlockFixed {
                            state: base,
                            coeff_idx,
                        },
                    );
                } else {
                    self.storage.push(&mut self.code, Op::DcBlock(base));
                }
            }
        }
    }

    /// Emit the `lag`/`smooth` smoothing coefficient onto the stack.
    ///
    /// Alpha depends on the *evaluation* rate, i.e. how often the `Lag` op steps:
    /// once per block in a control script (`cr`), once per **sample** in an
    /// audio-rate script (`sr`). Only the control rate is known at compile time
    /// ([`CompileOptions::control_rate`]), so a constant time folds its coefficient
    /// here (coefficient caching) for the control dialect; the audio dialect
    /// derives `alpha = 1 - exp(-1 / (t * sr))` at runtime from the `sr` context
    /// var. That keeps the requested time constant honest at any device / offline
    /// render rate — exactly like `slew`/`phasor`, which take their timing from the
    /// evaluator's `dt` rather than a folded constant. Folding it against `cr`
    /// instead would make an audio-rate `smooth(x, 5ms)` smooth one *block size*
    /// too fast (~80 µs at 48 kHz / 64-sample blocks).
    fn emit_lag_alpha(&mut self, time: &Expr, depth: usize) {
        let direct_const = const_eval(time, self.portable);
        let propagated_const = if direct_const.is_some() {
            direct_const
        } else {
            self.const_eval(time)
        };
        if let Some(t) = propagated_const {
            if !self.audio_rate {
                self.emit_const(self.lag_alpha(t));
                return;
            }
            // Audio rate, constant time: `t <= 0` degenerates to "follow instantly".
            if t <= 0.0 {
                self.emit_const(1.0);
                return;
            }
            if self.fixed_audio_rate {
                // Account for the ops, `Context::Sr` slot, and extra transient
                // stack entry (`d + 2` vs `d + 1`) that generic audio compilation
                // would use so admission matches authoring checks.
                self.rate_bound_omitted_sr = true;
                self.rate_bound_saved_ops = self
                    .rate_bound_saved_ops
                    .saturating_add(if direct_const.is_some() { 6 } else { 2 });
                self.rate_bound_alpha_sites.push(self.code.len());
                if self.control_rate <= 0.0 {
                    self.emit_const(1.0);
                    return;
                }
                // Preserve exact arithmetic order:
                // - direct constant time used `(-1.0 / t) / sr` -> `1.0 - exp(...)`
                // - local-propagated time previously took the dynamic path
                //   `-1.0 / (t * sr)` -> `(1.0 - exp(...)).clamp(0.0, 1.0)`
                let alpha = if direct_const.is_some() {
                    let exponent = (-1.0_f32 / t) / self.control_rate;
                    1.0_f32 - exponent.exp()
                } else {
                    let exponent = -1.0_f32 / (t * self.control_rate);
                    (1.0_f32 - exponent.exp()).clamp(0.0, 1.0)
                };
                self.emit_const(alpha);
                return;
            }
            if direct_const.is_some() {
                self.emit_const(-1.0 / t);
                self.push_source(SourceInput::Context(Context::Sr));
                self.storage.push(&mut self.code, Op::Div); // -1 / (t * sr)
                self.storage.push(&mut self.code, Op::Call(Builtin::Exp));
                self.storage.push(&mut self.code, Op::Neg);
                self.emit_const(1.0);
                self.storage.push(&mut self.code, Op::Add); // 1 - exp(...)
                return;
            }
            // Generic audio rate with a local-propagated time: keep the exact
            // dynamic `Op::LagAlpha` arithmetic order (`-1 / (t * sr)`).
            self.emit_const(t);
            self.push_source(SourceInput::Context(Context::Sr));
            self.storage.push(&mut self.code, Op::LagAlpha);
            return;
        }
        let rate = if self.audio_rate {
            Context::Sr
        } else {
            Context::Cr
        };
        // Both Host and Portable lower dynamic `lag`/`smooth` to `Op::LagAlpha`,
        // matching constant-time `lag_alpha` (including `t <= 0 -> alpha = 1`).
        self.compile_expr(time, depth + 1);
        self.push_source(SourceInput::Context(rate));
        self.storage.push(&mut self.code, Op::LagAlpha);
    }

    fn const_eval(&self, expr: &Expr) -> Option<f32> {
        if self.optimize {
            self.const_eval_host(expr, 0)
        } else {
            const_eval(expr, self.portable)
        }
    }

    /// Host-mode constant evaluator: extends pure `const_eval` with immutable
    /// compile-time constant `let` bindings and `len(arr)` inside compound
    /// constant expressions. Preserves exact `f32` bits and never folds
    /// side-effecting or array-indexing expressions (so out-of-bounds array
    /// index warnings remain intact).
    fn const_eval_host(&self, e: &Expr, depth: usize) -> Option<f32> {
        if depth > MAX_CONST_EVAL_DEPTH {
            return None;
        }
        match e {
            Expr::Number { value, unit, .. } => Some(fold_duration(*value, *unit)),
            Expr::Var { name, .. } => {
                if let Some(idx) = self.locals.iter().position(|n| n == name) {
                    return self.local_consts.get(idx).copied().flatten();
                }
                constant_value(name)
            }
            Expr::Unary { op, rhs, .. } => {
                let v = self.const_eval_host(rhs, depth + 1)?;
                Some(match op {
                    UnaryOp::Neg => -v,
                    UnaryOp::Not => b2f(v == 0.0),
                })
            }
            Expr::Binary { op, lhs, rhs, .. } => {
                let a = self.const_eval_host(lhs, depth + 1)?;
                let b = self.const_eval_host(rhs, depth + 1)?;
                Some(fold_binary(*op, a, b, false))
            }
            Expr::Ternary {
                cond, then, els, ..
            } => {
                let c = self.const_eval_host(cond, depth + 1)?;
                let t = self.const_eval_host(then, depth + 1)?;
                let f = self.const_eval_host(els, depth + 1)?;
                Some(if c != 0.0 { t } else { f })
            }
            Expr::Call { name, args, .. } => {
                if name == "len"
                    && args.len() == 1
                    && let Expr::Var { name: arr_name, .. } = &args[0]
                    && let Some((_, len)) = self.find_array(arr_name)
                {
                    return Some(f32::from(len));
                }
                let spec = resolve_fn(name)?;
                let FnKind::Stateless(builtin) = spec.kind else {
                    return None;
                };
                if args.len() != builtin.arity() || args.len() > 3 {
                    return None;
                }
                let mut vals = [0.0f32; 3];
                for (k, arg) in args.iter().enumerate() {
                    vals[k] = self.const_eval_host(arg, depth + 1)?;
                }
                Some(builtin.eval(&vals[..args.len()]))
            }
            Expr::Index { .. } | Expr::Error { .. } => None,
        }
    }

    fn lag_alpha(&self, t_seconds: f32) -> f32 {
        if self.control_rate <= 0.0 || t_seconds <= 0.0 {
            return 1.0;
        }
        let exponent = -1.0 / (self.control_rate * t_seconds);
        let decay = if self.portable {
            libm::expf(exponent)
        } else {
            exponent.exp()
        };
        (1.0 - decay).clamp(0.0, 1.0)
    }

    // ---- emit helpers -----------------------------------------------------

    fn emit_const(&mut self, v: f32) {
        let idx = self.intern_const(v);
        self.storage.push(&mut self.code, Op::PushConst(idx));
    }

    fn intern_const(&mut self, v: f32) -> u16 {
        if let Some(i) = self
            .constants
            .iter()
            .position(|&c| c.to_bits() == v.to_bits() || (c.is_nan() && v.is_nan()))
        {
            return i as u16;
        }
        let index = self.constants.len() as u16;
        self.storage.push(&mut self.constants, v);
        index
    }

    fn push_source(&mut self, input: SourceInput) {
        let slot = if let Some(i) = self.inputs.iter().position(|x| *x == input) {
            i as u16
        } else {
            self.storage.push(&mut self.inputs, input);
            if self.storage.failed() {
                return;
            }
            let i = (self.inputs.len() - 1) as u16;
            if self.inputs.len() > MAX_SOURCES {
                self.error(
                    Span::new(0, 0),
                    format_args!("too many sources (max {MAX_SOURCES})"),
                );
            }
            i
        };
        self.storage.push(&mut self.code, Op::PushSource(slot));
    }

    fn alloc_state(&mut self, cells: u16, span: Span) -> u16 {
        let base = self.next_state;
        self.next_state = self.next_state.saturating_add(cells);
        if self.next_state as usize > MAX_STATE {
            self.error(span, format_args!("too much state (max {MAX_STATE} cells)"));
        }
        base
    }
}

/// Check whether any rate-bound specialized `PushConst(alpha)` site would have
/// exceeded `MAX_STACK` under generic audio compilation (which pushes one extra
/// transient operand `Context::Sr` on top of the alpha/time constant).
fn generic_rate_bound_stack_overflow(code: &[Op], alpha_sites: &[usize]) -> Option<usize> {
    let mut depth = 0usize;
    let mut next_site = 0usize;
    for (idx, op) in code.iter().enumerate() {
        let (pops, pushes) = op.stack_effect();
        depth = depth.checked_sub(pops)?.checked_add(pushes)?;
        if alpha_sites.get(next_site).copied() == Some(idx) {
            next_site += 1;
            let generic_peak = depth.saturating_add(1);
            if generic_peak > MAX_STACK {
                return Some(generic_peak);
            }
        }
    }
    None
}

// ---- constant folding (shared scalar math via Builtin::eval) ---------------

/// Find the last statement index in `program` where local `name` is read
/// (`stmt_idx` if never read later; `program.body.len()` if read in any output).
fn local_last_use(name: &str, def_idx: usize, program: &Program) -> usize {
    let mut last = def_idx;
    for (idx, stmt) in program.body.iter().enumerate().skip(def_idx + 1) {
        let expr = match stmt {
            BodyStmt::Local(l) => &l.expr,
            BodyStmt::Assign(a) => &a.expr,
            BodyStmt::DelayWrite(w) => &w.expr,
        };
        if expr_uses_var(expr, name, 0) {
            last = idx;
        }
    }
    for out in &program.outputs {
        if expr_uses_var(&out.expr, name, 0) {
            return program.body.len();
        }
    }
    last
}

fn expr_uses_var(expr: &Expr, name: &str, depth: usize) -> bool {
    if depth > MAX_CONST_EVAL_DEPTH {
        return true; // conservative fallback keeps slot live
    }
    match expr {
        Expr::Var { name: n, .. } => n == name,
        Expr::Unary { rhs, .. } => expr_uses_var(rhs, name, depth + 1),
        Expr::Binary { lhs, rhs, .. } => {
            expr_uses_var(lhs, name, depth + 1) || expr_uses_var(rhs, name, depth + 1)
        }
        Expr::Ternary {
            cond, then, els, ..
        } => {
            expr_uses_var(cond, name, depth + 1)
                || expr_uses_var(then, name, depth + 1)
                || expr_uses_var(els, name, depth + 1)
        }
        Expr::Call { args, .. } => args.iter().any(|a| expr_uses_var(a, name, depth + 1)),
        Expr::Index { index, .. } => expr_uses_var(index, name, depth + 1),
        Expr::Number { .. } | Expr::Error { .. } => false,
    }
}

const MAX_CONST_EVAL_DEPTH: usize = 64;

fn const_eval(e: &Expr, portable: bool) -> Option<f32> {
    const_eval_depth(e, portable, 0)
}

fn const_eval_depth(e: &Expr, portable: bool, depth: usize) -> Option<f32> {
    if depth > MAX_CONST_EVAL_DEPTH {
        return None;
    }
    match e {
        Expr::Number { value, unit, .. } => Some(fold_duration(*value, *unit)),
        Expr::Var { name, .. } => constant_value(name),
        Expr::Unary { op, rhs, .. } => {
            let v = const_eval_depth(rhs, portable, depth + 1)?;
            Some(match op {
                UnaryOp::Neg => -v,
                UnaryOp::Not => b2f(v == 0.0),
            })
        }
        Expr::Binary { op, lhs, rhs, .. } => {
            let a = const_eval_depth(lhs, portable, depth + 1)?;
            let b = const_eval_depth(rhs, portable, depth + 1)?;
            Some(fold_binary(*op, a, b, portable))
        }
        Expr::Ternary {
            cond, then, els, ..
        } => {
            let c = const_eval_depth(cond, portable, depth + 1)?;
            let t = const_eval_depth(then, portable, depth + 1)?;
            let f = const_eval_depth(els, portable, depth + 1)?;
            Some(if c != 0.0 { t } else { f })
        }
        Expr::Call { name, args, .. } => {
            let spec = resolve_fn(name)?;
            let FnKind::Stateless(builtin) = spec.kind else {
                return None;
            };
            if args.len() != builtin.arity() || args.len() > 3 {
                return None;
            }
            let mut vals = [0.0f32; 3];
            for (k, arg) in args.iter().enumerate() {
                vals[k] = const_eval_depth(arg, portable, depth + 1)?;
            }
            Some(if portable {
                builtin.eval_portable(&vals[..args.len()])
            } else {
                builtin.eval(&vals[..args.len()])
            })
        }
        // Indexing needs the compiler's array registry (the constant pool), which
        // a free function cannot see — it is lowered to `IndexConst`, not folded.
        Expr::Index { .. } | Expr::Error { .. } => None,
    }
}

fn fold_duration(value: f64, unit: Option<DurationUnit>) -> f32 {
    let seconds = match unit {
        Some(DurationUnit::Millis) => value * 0.001,
        Some(DurationUnit::Seconds) | None => value,
    };
    seconds as f32
}

fn fold_binary(op: BinaryOp, a: f32, b: f32, portable: bool) -> f32 {
    match op {
        BinaryOp::Add => a + b,
        BinaryOp::Sub => a - b,
        BinaryOp::Mul => a * b,
        BinaryOp::Div => safe_div(a, b),
        BinaryOp::Rem => {
            if b == 0.0 {
                0.0
            } else if portable {
                libm::fmodf(a, b)
            } else {
                a % b
            }
        }
        BinaryOp::Pow => {
            if portable {
                libm::powf(a, b)
            } else {
                a.powf(b)
            }
        }
        BinaryOp::Eq => b2f(a == b),
        BinaryOp::Ne => b2f(a != b),
        BinaryOp::Lt => b2f(a < b),
        BinaryOp::Gt => b2f(a > b),
        BinaryOp::Le => b2f(a <= b),
        BinaryOp::Ge => b2f(a >= b),
        BinaryOp::And => b2f(a != 0.0 && b != 0.0),
        BinaryOp::Or => b2f(a != 0.0 || b != 0.0),
    }
}

fn binary_op(op: BinaryOp) -> Op {
    match op {
        BinaryOp::Add => Op::Add,
        BinaryOp::Sub => Op::Sub,
        BinaryOp::Mul => Op::Mul,
        BinaryOp::Div => Op::Div,
        BinaryOp::Rem => Op::Rem,
        BinaryOp::Pow => Op::Call(Builtin::Pow),
        BinaryOp::Eq => Op::Eq,
        BinaryOp::Ne => Op::Ne,
        BinaryOp::Lt => Op::Lt,
        BinaryOp::Gt => Op::Gt,
        BinaryOp::Le => Op::Le,
        BinaryOp::Ge => Op::Ge,
        BinaryOp::And => Op::And,
        BinaryOp::Or => Op::Or,
    }
}

fn b2f(cond: bool) -> f32 {
    if cond { 1.0 } else { 0.0 }
}

/// The diagnostic for an output member used in the wrong dialect. A bare mono
/// `out` only reaches here in `note_event` mode (it is allowed everywhere else).
fn channel_reject_msg(channel: OutChannel) -> &'static str {
    match channel {
        OutChannel::Left | OutChannel::Right => {
            "`out.left`/`out.right` (stereo output) is only available in an audio-rate script"
        }
        OutChannel::Pitch | OutChannel::Vel | OutChannel::Dur | OutChannel::Gate => {
            "`out.pitch`/`out.vel`/`out.dur`/`out.gate` is only available in a note-event script"
        }
        OutChannel::Mono => {
            "a note-event script writes `out.pitch`/`out.vel`/`out.dur`/`out.gate`, not a bare `out`"
        }
        OutChannel::Out(_) => {
            "`out1`..`out4` (numbered CV output) is only available in a control-ports (Script module) script"
        }
    }
}

/// Whether `name` is a control-ports reserved port token (`in1..in4` /
/// `out1..out4`). Those names belong to the `Script` module's CV ports, so a
/// control-ports script cannot bind (`src`/`let`/`state`/`arr`) or assign over
/// them. The caller ANDs this with its `control_ports` flag.
fn control_ports_reserves(name: &str) -> bool {
    symbols::note_input(name).is_some() || matches!(symbols::output_port_index(name), Some(Ok(_)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{EvalContext, NoteOutputs, RegisterFile};

    const CR: f32 = 750.0;
    const SEED: u64 = 0x5EED;

    fn compile_ok(src: &str) -> CompiledProgram {
        let (prog, diags) = compile(src, &CompileOptions::default());
        let errors: Vec<_> = diags.iter().filter(|d| d.is_error()).collect();
        assert!(errors.is_empty(), "unexpected errors: {errors:?}");
        prog.expect("a compiled program")
    }

    fn errors(src: &str) -> Vec<String> {
        let (_prog, diags) = compile(src, &CompileOptions::default());
        diags
            .into_iter()
            .filter(Diagnostic::is_error)
            .map(|d| d.message)
            .collect()
    }

    /// Evaluate a program, filling each source via `fill`.
    fn eval(prog: &CompiledProgram, fill: impl Fn(&SourceInput) -> f32) -> f32 {
        let sources: Vec<f32> = prog.inputs.iter().map(fill).collect();
        let mut regs = RegisterFile::new(0, SEED);
        prog.script.eval(&sources, &mut regs, &EvalContext::new(CR))
    }

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn constant_expression_folds() {
        let prog = compile_ok("out = 1 + 2 * 3");
        assert!(prog.inputs.is_empty());
        // Fully folded → 1 logical instruction, 0 register ops (direct pre-loaded constant).
        assert_eq!(prog.script.admission().logical_instructions, 1);
        assert!(prog.script.code().is_empty());
        assert!(approx(eval(&prog, |_| 0.0), 7.0));
    }

    #[test]
    fn macro_source_is_read() {
        let prog = compile_ok("out = velocity * 0.6");
        assert_eq!(prog.inputs, vec![SourceInput::Macro(Macro::Velocity)]);
        assert!(approx(eval(&prog, |_| 0.5), 0.3));
    }

    #[test]
    fn transport_context_vars_compile_and_eval() {
        // The Phase-1 transport sources are context vars: they compile to
        // `Context` inputs and the VM reads them straight from the source slice.
        let prog = compile_ok("out = sin(beat * tau) * playing");
        assert!(prog.inputs.contains(&SourceInput::Context(Context::Beat)));
        assert!(
            prog.inputs
                .contains(&SourceInput::Context(Context::Playing))
        );

        // beat = 0.25 → sin(tau/4) = 1; playing = 1 → out = 1.
        let out = eval(&prog, |inp| match inp {
            SourceInput::Context(Context::Beat) => 0.25,
            SourceInput::Context(Context::Playing) => 1.0,
            _ => 0.0,
        });
        assert!(approx(out, 1.0));
        // playing = 0 mutes regardless of beat.
        let muted = eval(&prog, |inp| match inp {
            SourceInput::Context(Context::Beat) => 0.25,
            _ => 0.0,
        });
        assert!(approx(muted, 0.0));
    }

    #[test]
    fn transport_context_names_are_reserved() {
        // Predefined context vars cannot be shadowed by a `src` binding.
        for name in ["beat", "bar_phase", "tempo", "playing"] {
            let errs = errors(&format!("src {name} = lfo-1.out\nout = {name}"));
            assert!(
                !errs.is_empty(),
                "binding reserved context var `{name}` must be a compile error"
            );
        }
    }

    #[test]
    fn the_demo_program() {
        let prog = compile_ok("src lfo = lfo-1.out\nout = lfo * 0.45 + velocity * 0.6");
        let out = eval(&prog, |inp| match inp {
            SourceInput::Module {
                module,
                instance,
                member,
            } if module == "lfo" && *instance == 1 && member == "out" => 1.0,
            SourceInput::Macro(Macro::Velocity) => 1.0,
            _ => 0.0,
        });
        assert!(approx(out, 1.05));
    }

    #[test]
    fn cross_source_multiply() {
        let prog = compile_ok("src lfo = lfo-1.out\nout = lfo * velocity");
        let out = eval(&prog, |inp| match inp {
            SourceInput::Module { .. } => 0.8,
            SourceInput::Macro(_) => 0.5,
            SourceInput::Context(_)
            | SourceInput::AudioIn(_)
            | SourceInput::NoteField(_)
            | SourceInput::NoteInput(_)
            | SourceInput::ControlIn(_)
            | SourceInput::LocalParam(_) => 0.0,
        });
        assert!(approx(out, 0.4));
    }

    #[test]
    fn ternary_is_eager_and_selects() {
        let prog = compile_ok("out = velocity > 0.8 ? 1 : 0");
        assert!(approx(eval(&prog, |_| 0.9), 1.0));
        assert!(approx(eval(&prog, |_| 0.5), 0.0));
    }

    #[test]
    fn local_resolves_before_use() {
        let prog = compile_ok("let depth = lerp(0.2, 1.0, velocity)\nout = depth");
        assert!(approx(eval(&prog, |_| 0.5), 0.6));
    }

    #[test]
    fn lag_with_constant_time_caches_coefficient() {
        // alpha folded; first block from rest = alpha * x with x = 1.
        let prog = compile_ok("out = lag(velocity, 50ms)");
        let alpha = 1.0 - (-1.0f32 / (CR * 0.05)).exp();
        assert!(approx(eval(&prog, |_| 1.0), alpha));
    }

    #[test]
    fn smooth_is_an_alias_for_lag() {
        let lag = compile_ok("out = lag(velocity, 50ms)");
        let smooth = compile_ok("out = smooth(velocity, 50ms)");
        assert_eq!(smooth.script.code(), lag.script.code());
        assert_eq!(smooth.script.constants(), lag.script.constants());
        assert!(approx(eval(&smooth, |_| 1.0), eval(&lag, |_| 1.0)));
    }

    #[test]
    fn lag_with_dynamic_time_computes_alpha_at_runtime() {
        // A non-constant time emits the `1 - exp(-1/(t*cr))` bytecode; with the
        // same 0.05 s it must match the constant-folded path (guards the Div
        // operand order in the runtime-alpha lowering).
        let prog = compile_ok("out = lag(velocity, mod_wheel)");
        let alpha = 1.0 - (-1.0f32 / (CR * 0.05)).exp();
        let out = eval(&prog, |inp| match inp {
            SourceInput::Macro(Macro::Velocity) => 1.0,
            SourceInput::Macro(Macro::ModWheel) => 0.05,
            SourceInput::Context(Context::Cr) => CR,
            _ => 0.0,
        });
        assert!(
            approx(out, alpha),
            "dynamic lag {out} != constant alpha {alpha}"
        );
        // Nonpositive dynamic time matches constant `lag(x, 0)` (follows immediately: alpha = 1).
        for t in [0.0_f32, -0.0_f32, -0.05_f32, -10.0_f32] {
            let v = eval(&prog, |inp| match inp {
                SourceInput::Macro(Macro::Velocity) => 0.75,
                SourceInput::Macro(Macro::ModWheel) => t,
                SourceInput::Context(Context::Cr) => CR,
                _ => 0.0,
            });
            assert_eq!(v, 0.75, "dynamic lag with t={t} must follow immediately");
        }
        // Infinite smoothing time holds at 0.
        let held = eval(&prog, |inp| match inp {
            SourceInput::Macro(Macro::Velocity) => 0.75,
            SourceInput::Macro(Macro::ModWheel) => f32::INFINITY,
            SourceInput::Context(Context::Cr) => CR,
            _ => 0.0,
        });
        assert_eq!(held, 0.0);
    }

    #[test]
    fn slew_clamps_negative_rates_independently_to_zero() {
        let prog = compile_ok("out = slew(velocity, mod_wheel, aftertouch)");
        let mut regs = RegisterFile::new(0, 1);
        let ctx = EvalContext::new(10.0); // dt = 0.1
        let step = |regs: &mut RegisterFile, x: f32, up: f32, down: f32| {
            let sources: Vec<f32> = prog
                .inputs
                .iter()
                .map(|inp| match inp {
                    SourceInput::Macro(Macro::Velocity) => x,
                    SourceInput::Macro(Macro::ModWheel) => up,
                    SourceInput::Macro(Macro::Aftertouch) => down,
                    _ => 0.0,
                })
                .collect();
            prog.script.eval(&sources, regs, &ctx)
        };
        // Negative rise freezes upward motion at 0.
        assert_eq!(step(&mut regs, 1.0, -5.0, 2.0), 0.0);
        // Signed-zero rise also freezes upward motion.
        assert_eq!(step(&mut regs, 1.0, -0.0, 2.0), 0.0);
        // Positive rise advances by up * dt = 0.5 while negative fall is independent.
        assert!(approx(step(&mut regs, 1.0, 5.0, -10.0), 0.5));
        // Now target drops below 0.5: negative fall freezes downward motion at 0.5.
        assert!(approx(step(&mut regs, 0.0, 5.0, -10.0), 0.5));
        // Positive fall moves down by down * dt = 0.2 -> 0.3.
        assert!(approx(step(&mut regs, 0.0, -5.0, 2.0), 0.3));
    }

    #[test]
    fn host_const_prop_and_local_slot_reuse_are_bit_exact_with_unoptimized() {
        let programs = [
            // Pure constant propagation + signed zero preservation.
            "let unused = 0\nlet z = -0\nlet k = 2 * pi\nout = atan2(z, -1) + sin(velocity * k)",
            // `len(arr)` folded inside compound expressions.
            "arr t = [0.1, 0.2, 0.3, 0.4]\nlet span = len(t) - 1\nlet scale = 1 / len(t)\nout = table_lin(t, velocity * span) + scale",
            // Sequential non-overlapping locals reuse physical slot 0.
            "let a = velocity * 2\nlet b = a + 0.5\nlet c = b * b\nlet d = c - 0.1\nout = d",
            // Unused stateful local keeps its eager PRNG/phasor side effect.
            "let drop_rng = rand()\nlet keep = rand()\nout = keep + velocity",
            // Constant `let` passed to `pulse` must not turn a previously accepted dynamic pulse into an error.
            "let d = 1\nout = pulse(d)",
        ];
        for src in programs {
            let opts = CompileOptions::default();
            let (opt, d_opt) = compile(src, &opts);
            let (unopt, d_unopt) = compile_unoptimized(src, &opts, false);
            assert_eq!(d_opt, d_unopt, "diagnostics diverged for `{src}`");
            let opt = opt.expect("opt compiled");
            let unopt = unopt.expect("unopt compiled");
            let mut r_opt = RegisterFile::new(0, 99);
            let mut r_unopt = RegisterFile::new(0, 99);
            let ctx = EvalContext::new(CR);
            for step in 0..8 {
                let fill = |inp: &SourceInput| match inp {
                    SourceInput::Macro(Macro::Velocity) => 0.1 * step as f32,
                    SourceInput::Context(Context::Beat) => step as f32 * 0.5,
                    SourceInput::Context(Context::Cr) => CR,
                    _ => 0.0,
                };
                let s_opt: Vec<f32> = opt.inputs.iter().map(fill).collect();
                let s_unopt: Vec<f32> = unopt.inputs.iter().map(fill).collect();
                let v_opt = opt.script.eval(&s_opt, &mut r_opt, &ctx);
                let v_unopt = unopt.script.eval(&s_unopt, &mut r_unopt, &ctx);
                assert_eq!(
                    v_opt.to_bits(),
                    v_unopt.to_bits(),
                    "bit mismatch at step {step} for `{src}`: opt={v_opt} unopt={v_unopt}"
                );
            }
        }
        // Verify physical scratch compaction and dead-temp register reuse:
        // 4 sequential locals only need <= 1 logical local slot and minimal registers.
        let (compact, _) = compile(
            "let a = velocity * 2\nlet b = a + 0.5\nlet c = b * b\nlet d = c - 0.1\nout = d",
            &CompileOptions::default(),
        );
        let compact = compact.unwrap().script;
        assert!(
            compact.admission().logical_locals <= 2,
            "expected compacted local slots <= 2, got {}",
            compact.admission().logical_locals
        );
        assert!(
            compact.reg_count() <= 7,
            "expected dead-temp register recycling (<= 7 regs), got {}",
            compact.reg_count()
        );
    }

    #[test]
    fn rate_bound_audio_lag_matches_generic_audio_bit_for_bit_across_oversampling() {
        for rate in [48_000.0_f32, 96_000.0_f32, 192_000.0_f32] {
            let src = "out = smooth(in, 5ms)";
            let (bound, _, d1) = compile_rate_bound_audio_with_ast(src, rate);
            assert!(d1.is_empty(), "{d1:?}");
            let bound = bound.unwrap();
            let (generic, d2) = compile(
                src,
                &CompileOptions {
                    audio_rate: true,
                    control_rate: rate,
                    ..CompileOptions::default()
                },
            );
            assert!(d2.is_empty(), "{d2:?}");
            let generic = generic.unwrap();

            // Rate-bound version eliminates `Context::Sr` and shrinks bytecode.
            assert!(
                !bound.inputs.contains(&SourceInput::Context(Context::Sr)),
                "rate-bound smooth should not require Sr source"
            );
            assert!(bound.script.code().len() < generic.script.code().len());

            // Bit-identical sample outputs across a block.
            let mut r_b = RegisterFile::new(0, 1);
            let mut r_g = RegisterFile::new(0, 1);
            let ctx = EvalContext::audio(rate);
            for i in 0..64 {
                let sample = (i as f32 * 0.1).sin();
                let sb: Vec<f32> = bound
                    .inputs
                    .iter()
                    .map(|inp| match inp {
                        SourceInput::AudioIn(_) => sample,
                        SourceInput::Context(Context::Sr) => rate,
                        _ => 0.0,
                    })
                    .collect();
                let sg: Vec<f32> = generic
                    .inputs
                    .iter()
                    .map(|inp| match inp {
                        SourceInput::AudioIn(_) => sample,
                        SourceInput::Context(Context::Sr) => rate,
                        _ => 0.0,
                    })
                    .collect();
                let vb = bound.script.eval(&sb, &mut r_b, &ctx);
                let vg = generic.script.eval(&sg, &mut r_g, &ctx);
                assert_eq!(
                    vb.to_bits(),
                    vg.to_bits(),
                    "rate={rate} sample={i}: bound={vb} generic={vg}"
                );
            }

            // If the script independently reads `sr`, `Context::Sr` is preserved.
            let (with_sr, _, d3) =
                compile_rate_bound_audio_with_ast("out = smooth(in, 5ms) + (1 / sr)", rate);
            assert!(d3.is_empty(), "{d3:?}");
            assert!(
                with_sr
                    .unwrap()
                    .inputs
                    .contains(&SourceInput::Context(Context::Sr)),
                "explicit `sr` read must remain in inputs"
            );

            // Propagated constant local time (`let t = 0.000106; out = lag(in, t)`)
            // must preserve the dynamic `-1 / (t * sr)` arithmetic order bit-for-bit.
            let local_src = "let t = 0.000106\nout = lag(in, t)";
            let (opt_local, _, dl1) = compile_rate_bound_audio_with_ast(local_src, rate);
            assert!(dl1.is_empty(), "{dl1:?}");
            let opt_local = opt_local.unwrap();
            let (unopt_local, dl2) = compile_unoptimized(
                local_src,
                &CompileOptions {
                    audio_rate: true,
                    control_rate: rate,
                    ..CompileOptions::default()
                },
                false,
            );
            assert!(dl2.is_empty(), "{dl2:?}");
            let unopt_local = unopt_local.unwrap();
            let mut r_ol = RegisterFile::new(0, 1);
            let mut r_ul = RegisterFile::new(0, 1);
            for i in 0..64 {
                let sample = (i as f32 * 0.1).sin();
                let s_ol: Vec<f32> = opt_local
                    .inputs
                    .iter()
                    .map(|inp| match inp {
                        SourceInput::AudioIn(_) => sample,
                        SourceInput::Context(Context::Sr) => rate,
                        _ => 0.0,
                    })
                    .collect();
                let s_ul: Vec<f32> = unopt_local
                    .inputs
                    .iter()
                    .map(|inp| match inp {
                        SourceInput::AudioIn(_) => sample,
                        SourceInput::Context(Context::Sr) => rate,
                        _ => 0.0,
                    })
                    .collect();
                let v_ol = opt_local.script.eval(&s_ol, &mut r_ol, &ctx);
                let v_ul = unopt_local.script.eval(&s_ul, &mut r_ul, &ctx);
                assert_eq!(
                    v_ol.to_bits(),
                    v_ul.to_bits(),
                    "local-propagated lag mismatch at rate={rate} sample={i}: opt={v_ol} unopt={v_ul}"
                );
            }
        }
    }

    #[test]
    fn shadowing_a_builtin_is_an_error() {
        assert!(
            errors("let sin = 2\nout = sin")
                .iter()
                .any(|e| e.contains("shadow"))
        );
        assert!(
            errors("src velocity = lfo-1.out\nout = 0")
                .iter()
                .any(|e| e.contains("shadow"))
        );
    }

    #[test]
    fn unknown_identifier_and_function() {
        assert!(
            errors("out = foo")
                .iter()
                .any(|e| e.contains("unknown identifier"))
        );
        assert!(
            errors("out = bogus(1)")
                .iter()
                .any(|e| e.contains("unknown function"))
        );
    }

    #[test]
    fn cr_and_sr_are_distinct_context_vars() {
        // `cr` is the control rate (`sample_rate / block_size`); `sr` is the audio
        // sample rate. Both resolve, to *different* source registers, so a script
        // can read either without one aliasing the other.
        compile_ok("out = cr");
        let prog = compile_ok("out = sr");
        assert_eq!(
            prog.inputs,
            vec![SourceInput::Context(Context::Sr)],
            "`sr` resolves to the audio sample-rate context var"
        );
        // Reading `sr` must pick up the Sr fill, not the Cr fill.
        let out = eval(&prog, |inp| match inp {
            SourceInput::Context(Context::Sr) => 48_000.0,
            SourceInput::Context(Context::Cr) => 750.0,
            _ => 0.0,
        });
        assert!(approx(out, 48_000.0), "`sr` read the wrong register: {out}");
    }

    #[test]
    fn note_hz_resolves_to_the_voice_frequency_var() {
        // `note_hz` is the voice's playing frequency; it must resolve to its own
        // context register, distinct from the raw `note` macro.
        let prog = compile_ok("out = note_hz");
        assert_eq!(prog.inputs, vec![SourceInput::Context(Context::NoteHz)]);
        let out = eval(&prog, |inp| match inp {
            SourceInput::Context(Context::NoteHz) => 220.0,
            SourceInput::Macro(Macro::Note) => 57.0,
            _ => 0.0,
        });
        assert!(approx(out, 220.0), "`note_hz` read the wrong source: {out}");
    }

    #[test]
    fn arity_errors() {
        assert!(
            errors("out = clamp(1, 2)")
                .iter()
                .any(|e| e.contains("arguments"))
        );
        assert!(
            errors("out = rand(5)")
                .iter()
                .any(|e| e.contains("arguments"))
        );
    }

    fn eval_blocks(prog: &CompiledProgram, fill: impl Fn(&SourceInput) -> f32, n: usize) -> f32 {
        let sources: Vec<f32> = prog.inputs.iter().map(&fill).collect();
        let mut regs = RegisterFile::new(0, SEED);
        let ctx = EvalContext::new(CR);
        let mut last = 0.0;
        for _ in 0..n {
            last = prog.script.eval(&sources, &mut regs, &ctx);
        }
        last
    }

    #[test]
    fn synced_phasor_allocates_two_cells_and_resets() {
        // Non-synced phasor stays at one state cell; the synced overload bumps to
        // two (phase + prev-sync) so it never overwrites a neighbour.
        let plain = compile_ok("out = phasor(1)");
        assert_eq!(plain.script.state_count(), 1);
        let synced = compile_ok("out = phasor(1, gate_on)");
        assert_eq!(synced.script.state_count(), 2);

        // gate_on high on the first block resets to 0; otherwise it advances.
        let prog = compile_ok("out = phasor(187.5, gate_on)"); // 187.5/750 = 0.25/block
        let fill = |hi: bool| {
            move |inp: &SourceInput| match inp {
                SourceInput::Context(Context::GateOn) if hi => 1.0,
                _ => 0.0,
            }
        };
        let mut regs = RegisterFile::new(0, SEED);
        let ctx = EvalContext::new(CR);
        let src_lo: Vec<f32> = prog.inputs.iter().map(fill(false)).collect();
        let src_hi: Vec<f32> = prog.inputs.iter().map(fill(true)).collect();
        assert!(approx(prog.script.eval(&src_lo, &mut regs, &ctx), 0.25));
        assert!(approx(prog.script.eval(&src_lo, &mut regs, &ctx), 0.5));
        assert!(approx(prog.script.eval(&src_hi, &mut regs, &ctx), 0.0)); // edge reset
    }

    #[test]
    fn synced_accum_allocates_two_cells() {
        assert_eq!(compile_ok("out = accum(1)").script.state_count(), 1);
        assert_eq!(
            compile_ok("out = accum(1, gate_on)").script.state_count(),
            2
        );
    }

    #[test]
    fn rand_smooth_allocates_three_cells_and_wanders() {
        let prog = compile_ok("out = rand_smooth(2)");
        assert_eq!(prog.script.state_count(), 3);
        // Stays in [0,1) and is not flat-zero on cold start.
        let v = eval_blocks(&prog, |_| 0.0, 4);
        assert!((0.0..1.0).contains(&v), "out of range: {v}");
    }

    #[test]
    fn synced_state_counts_against_the_cap() {
        // 8 synced phasors = 16 cells (exactly the cap); a 9th overflows.
        let body = (0..8)
            .map(|_| "phasor(1, gate_on)")
            .collect::<Vec<_>>()
            .join(" + ");
        assert!(
            compile(&format!("out = {body}"), &CompileOptions::default())
                .0
                .is_some()
        );
        let over = (0..9)
            .map(|_| "phasor(1, gate_on)")
            .collect::<Vec<_>>()
            .join(" + ");
        assert!(
            errors(&format!("out = {over}"))
                .iter()
                .any(|e| e.contains("too much state"))
        );
    }

    #[test]
    fn unipolar_bipolar_fold_and_eval() {
        // Both are stateless builtins, so a constant argument folds.
        assert!(approx(
            eval(&compile_ok("out = unipolar(-1)"), |_| 0.0),
            0.0
        ));
        assert!(approx(eval(&compile_ok("out = unipolar(1)"), |_| 0.0), 1.0));
        assert!(approx(eval(&compile_ok("out = bipolar(0)"), |_| 0.0), -1.0));
        assert!(approx(eval(&compile_ok("out = bipolar(1)"), |_| 0.0), 1.0));
        // unipolar(bipolar(x)) is the identity.
        let prog = compile_ok("out = unipolar(bipolar(velocity))");
        assert!(approx(eval(&prog, |_| 0.7), 0.7));
    }

    #[test]
    fn pulse_fires_on_period_beat_edges() {
        // pulse(2) fires on first valid eval (beat 0) and whenever floor(beat/div) changes.
        let prog = compile_ok("out = pulse(2)");
        let mut regs = RegisterFile::new(0, SEED);
        let ctx = EvalContext::new(CR);
        let fire = |beat: f32, regs: &mut RegisterFile| {
            let sources: Vec<f32> = prog
                .inputs
                .iter()
                .map(|inp| match inp {
                    SourceInput::Context(Context::Beat) => beat,
                    _ => 0.0,
                })
                .collect();
            prog.script.eval(&sources, regs, &ctx)
        };
        assert!(approx(fire(0.0, &mut regs), 1.0)); // first valid eval (bucket 0)
        assert!(approx(fire(0.5, &mut regs), 0.0)); // still bucket 0
        assert!(approx(fire(1.5, &mut regs), 0.0)); // still bucket 0
        assert!(approx(fire(2.2, &mut regs), 1.0)); // bucket 1 → fires
        assert!(approx(fire(3.0, &mut regs), 0.0)); // still bucket 1
        assert!(approx(fire(0.1, &mut regs), 1.0)); // backward seek to bucket 0 → fires

        // Subdivisions (div=1, div=0.5) work cleanly too.
        let p_sub = compile_ok("out = pulse(0.5)");
        let mut regs_sub = RegisterFile::new(0, SEED);
        let fire_sub = |beat: f32, regs: &mut RegisterFile| p_sub.script.eval(&[beat], regs, &ctx);
        assert!(approx(fire_sub(0.0, &mut regs_sub), 1.0));
        assert!(approx(fire_sub(0.25, &mut regs_sub), 0.0));
        assert!(approx(fire_sub(0.5, &mut regs_sub), 1.0));
        assert!(approx(fire_sub(0.75, &mut regs_sub), 0.0));
        assert!(approx(fire_sub(1.0, &mut regs_sub), 1.0));

        // Dynamic divisor: invalid div<=0 outputs 0 and invalidates stored bucket.
        let p_dyn = compile_ok("out = pulse(velocity)");
        let mut regs_dyn = RegisterFile::new(0, SEED);
        let fire_dyn = |beat: f32, div: f32, regs: &mut RegisterFile| {
            let sources: Vec<f32> = p_dyn
                .inputs
                .iter()
                .map(|inp| match inp {
                    SourceInput::Context(Context::Beat) => beat,
                    SourceInput::Macro(Macro::Velocity) => div,
                    _ => 0.0,
                })
                .collect();
            p_dyn.script.eval(&sources, regs, &ctx)
        };
        assert!(approx(fire_dyn(0.0, 1.0, &mut regs_dyn), 1.0));
        assert!(approx(fire_dyn(0.2, 1.0, &mut regs_dyn), 0.0));
        assert!(approx(fire_dyn(0.3, 0.0, &mut regs_dyn), 0.0)); // invalidates
        assert!(approx(fire_dyn(0.4, 1.0, &mut regs_dyn), 1.0)); // re-armed
    }

    #[test]
    fn pulse_rejects_nonpositive_constant_divisors_and_note_uses_predicate() {
        for bad in ["pulse(0)", "pulse(-2)", "pulse(-0.5)"] {
            assert!(
                errors(&format!("out = {bad}"))
                    .iter()
                    .any(|e| e.contains("positive divisor")),
                "`{bad}` should be rejected"
            );
        }
        // Any positive divisor (including 1 and fractional) is accepted.
        for ok in [
            "pulse(1)",
            "pulse(0.5)",
            "pulse(0.25)",
            "pulse(4)",
            "pulse(2 + 2)",
        ] {
            assert_eq!(compile_ok(&format!("out = {ok}")).script.state_count(), 1);
        }
        // Stateless Note mode uses predicate `div > 0 && mod(beat, div) < min(1, div/2)`.
        let note_opts = CompileOptions {
            note_event: true,
            ..CompileOptions::default()
        };
        let (prog, diags) = compile("out.vel = pulse(0.5)", &note_opts);
        assert!(diags.is_empty(), "{diags:?}");
        let prog = prog.unwrap();
        assert_eq!(prog.script.state_count(), 0);
        let ctx = EvalContext::new(CR);
        let mut r = RegisterFile::new(0, SEED);
        assert!(approx(
            prog.script.eval_multi(&[0.0], &mut r, &ctx)[1].unwrap(),
            1.0
        ));
        assert!(approx(
            prog.script.eval_multi(&[0.2], &mut r, &ctx)[1].unwrap(),
            1.0
        ));
        assert!(approx(
            prog.script.eval_multi(&[0.25], &mut r, &ctx)[1].unwrap(),
            0.0
        ));
        assert!(approx(
            prog.script.eval_multi(&[0.5], &mut r, &ctx)[1].unwrap(),
            1.0
        ));
    }

    #[test]
    fn new_v2_dsp_builtins_fold_eval_and_enforce_dialect_gates() {
        // mod, wrap, fold, ftom, dbtoa, atodb (both constant-folded and runtime).
        assert!(approx(
            eval(&compile_ok("out = mod(-0.25, 1)"), |_| 0.0),
            0.75
        ));
        assert!(approx(eval(&compile_ok("out = mod(5, 0)"), |_| 0.0), 0.0));
        assert!(approx(eval(&compile_ok("out = mod(5, -2)"), |_| 0.0), 0.0));
        assert!(approx(
            eval(&compile_ok("out = wrap(1.25, -1, 1)"), |_| 0.0),
            -0.75
        ));
        assert!(approx(
            eval(&compile_ok("out = wrap(5, 2, 1)"), |_| 0.0),
            2.0
        ));
        assert!(approx(
            eval(&compile_ok("out = fold(1.2, -1, 1)"), |_| 0.0),
            0.8
        ));
        assert!(approx(
            eval(&compile_ok("out = fold(-1.2, -1, 1)"), |_| 0.0),
            -0.8
        ));
        assert!(approx(eval(&compile_ok("out = ftom(440)"), |_| 0.0), 69.0));
        assert!(approx(eval(&compile_ok("out = ftom(0)"), |_| 0.0), 0.0));
        assert!(approx(eval(&compile_ok("out = dbtoa(0)"), |_| 0.0), 1.0));
        assert!(approx(eval(&compile_ok("out = dbtoa(20)"), |_| 0.0), 10.0));
        assert!(approx(eval(&compile_ok("out = atodb(1)"), |_| 0.0), 0.0));
        assert!(approx(eval(&compile_ok("out = atodb(10)"), |_| 0.0), 20.0));
        assert!(approx(eval(&compile_ok("out = atodb(0)"), |_| 0.0), -120.0));
        assert!(approx(
            eval(&compile_ok("out = atodb(-5)"), |_| 0.0),
            -120.0
        ));

        // table_wrap interpolates periodically including last -> first.
        let tw = compile_ok("arr w = [0, 1, 2, 3]\nout = table_wrap(w, velocity)");
        assert!(approx(eval(&tw, |_| 3.5), 1.5)); // midpoint of 3 and 0
        assert!(approx(eval(&tw, |_| -0.5), 1.5)); // wraps to 3.5
        assert!(approx(eval(&tw, |_| 4.0), 0.0));

        // z1 / prev return previous sample and are rejected in note_event.
        let z = compile_ok("out = z1(velocity) + prev(velocity)");
        let mut r = RegisterFile::new(0, SEED);
        let ctx = EvalContext::new(CR);
        assert!(approx(z.script.eval(&[0.5], &mut r, &ctx), 0.0));
        assert!(approx(z.script.eval(&[0.25], &mut r, &ctx), 1.0));
        assert!(approx(z.script.eval(&[0.0], &mut r, &ctx), 0.5));
        let note_opts = CompileOptions {
            note_event: true,
            ..CompileOptions::default()
        };
        assert!(compile("out.vel = z1(note_vel)", &note_opts).0.is_none());

        // dc_block is audio-rate only and removes a constant DC offset.
        assert!(
            errors("out = dc_block(velocity)")
                .iter()
                .any(|e| e.contains("audio-rate"))
        );
        let audio_opts = CompileOptions {
            audio_rate: true,
            control_rate: 48_000.0,
            ..CompileOptions::default()
        };
        let (dc_gen, d1) = compile("out = dc_block(in)", &audio_opts);
        assert!(d1.is_empty(), "{d1:?}");
        let (dc_rb, _, d2) = compile_rate_bound_audio_with_ast("out = dc_block(in)", 48_000.0);
        assert!(d2.is_empty(), "{d2:?}");
        let dc_gen = dc_gen.unwrap();
        let dc_rb = dc_rb.unwrap();
        let mut r1 = RegisterFile::new(0, SEED);
        let mut r2 = RegisterFile::new(0, SEED);
        let actx = EvalContext::audio(48_000.0);
        let mut last1 = 1.0;
        let mut last2 = 1.0;
        for _ in 0..4800 {
            last1 = dc_gen.script.eval(&[1.0], &mut r1, &actx);
            last2 = dc_rb.script.eval(&[1.0], &mut r2, &actx);
        }
        assert!(last1.abs() < 0.01, "dc_block should decay DC: {last1}");
        assert!(
            (last1 - last2).abs() < 1e-6,
            "generic vs fixed dc_block drift: {last1} vs {last2}"
        );
    }

    #[test]
    fn table_lin_interpolates_an_array() {
        let prog = compile_ok("arr s = [0, 10, 20]\nout = table_lin(s, beat)");
        let at = |beat: f32| {
            eval(&prog, |inp| match inp {
                SourceInput::Context(Context::Beat) => beat,
                _ => 0.0,
            })
        };
        assert!(approx(at(0.5), 5.0));
        assert!(approx(at(1.5), 15.0));
    }

    #[test]
    fn scale_snap_snaps_to_an_array_scale() {
        let prog = compile_ok("arr maj = [0, 2, 4, 5, 7, 9, 11]\nout = scale_snap(beat, maj)");
        let snap = |p: f32| {
            eval(&prog, |inp| match inp {
                SourceInput::Context(Context::Beat) => p,
                _ => 0.0,
            })
        };
        assert!(approx(snap(3.4), 4.0));
        assert!(approx(snap(11.8), 12.0)); // octave-aware
    }

    #[test]
    fn array_fn_on_non_array_is_an_error() {
        assert!(
            errors("let x = 1\nout = table_lin(x, beat)")
                .iter()
                .any(|e| e.contains("not an array"))
        );
        assert!(
            errors("arr s = [1]\nout = scale_snap(beat, 5)")
                .iter()
                .any(|e| e.contains("expects an array name"))
        );
    }

    #[test]
    fn array_fn_arity_is_checked() {
        assert!(
            errors("arr s = [1, 2]\nout = table_lin(s)")
                .iter()
                .any(|e| e.contains("arguments"))
        );
    }

    #[test]
    fn array_builtins_are_reserved_names() {
        for name in ["table_lin", "scale_snap", "unipolar", "bipolar", "pulse"] {
            assert!(
                errors(&format!("let {name} = 1\nout = 0"))
                    .iter()
                    .any(|e| e.contains("shadow")),
                "`{name}` must be reserved"
            );
        }
    }

    #[test]
    fn state_cap_is_enforced() {
        // 17 accum() calls → 17 state cells > MAX_STATE (16).
        let body = (0..17)
            .map(|_| "accum(velocity)")
            .collect::<Vec<_>>()
            .join(" + ");
        let src = format!("out = {body}");
        assert!(errors(&src).iter().any(|e| e.contains("too much state")));
    }

    #[test]
    fn nesting_cap_is_enforced() {
        let body = vec!["velocity"; 40].join(" + ");
        let src = format!("out = {body}");
        assert!(errors(&src).iter().any(|e| e.contains("nesting too deep")));
    }

    #[test]
    fn array_step_sequencer_indexes_and_clamps() {
        // The headline example: a per-parameter step sequencer over `beat`.
        let prog = compile_ok("arr seq = [0, 0.5, 1, 0.25]\nout = seq[floor(beat) % 4]");
        let at = |beat: f32| {
            eval(&prog, |inp| match inp {
                SourceInput::Context(Context::Beat) => beat,
                _ => 0.0,
            })
        };
        assert!(approx(at(0.0), 0.0));
        assert!(approx(at(1.0), 0.5));
        assert!(approx(at(2.5), 1.0)); // floor(2.5) = 2 → seq[2]
        assert!(approx(at(3.0), 0.25));
        assert!(approx(at(4.0), 0.0)); // wraps via % 4
    }

    #[test]
    fn array_out_of_bounds_clamps_without_wrap() {
        // Without an explicit `% len`, an OOB index clamps to the edges.
        let prog = compile_ok("arr s = [10, 20, 30]\nout = s[beat]");
        let at = |beat: f32| {
            eval(&prog, |inp| match inp {
                SourceInput::Context(Context::Beat) => beat,
                _ => 0.0,
            })
        };
        assert!(approx(at(-5.0), 10.0));
        assert!(approx(at(99.0), 30.0));
    }

    #[test]
    fn array_constant_oob_index_warns_but_compiles() {
        // A provably-constant OOB index is a warning, not an error — the runtime
        // clamps safely, so the program still compiles.
        let (prog, diags) = compile("arr t = [1, 2, 3]\nout = t[5]", &CompileOptions::default());
        assert!(
            prog.is_some(),
            "OOB constant index must not be a hard error"
        );
        let warns: Vec<_> = diags
            .iter()
            .filter(|d| !d.is_error() && d.message.contains("out of bounds"))
            .collect();
        assert_eq!(warns.len(), 1, "expected one OOB warning, got {diags:?}");

        // A folded arithmetic index that lands OOB also warns (3 + 4 = 7).
        let (_p, folded) = compile(
            "arr t = [1, 2, 3]\nout = t[3 + 4]",
            &CompileOptions::default(),
        );
        assert!(
            folded
                .iter()
                .any(|d| !d.is_error() && d.message.contains("out of bounds"))
        );

        // A negative constant index warns too.
        let (_p, neg) = compile(
            "arr t = [1, 2, 3]\nout = t[0 - 1]",
            &CompileOptions::default(),
        );
        assert!(neg.iter().any(|d| d.message.contains("out of bounds")));

        // In-bounds constant and dynamic indices must NOT warn.
        for src in [
            "arr t = [1, 2, 3]\nout = t[2]",
            "arr t = [1, 2, 3]\nout = t[beat]",
        ] {
            let (_p, d) = compile(src, &CompileOptions::default());
            assert!(
                !d.iter().any(|x| x.message.contains("out of bounds")),
                "should not warn for `{src}`: {d:?}"
            );
        }
    }

    #[test]
    fn array_with_negative_and_folded_elements() {
        // Elements may be any constant expression (negatives, `pi`, arithmetic).
        let prog = compile_ok("arr s = [-0.3, 1 + 1, pi]\nout = s[1]");
        assert!(approx(eval(&prog, |_| 0.0), 2.0));
    }

    #[test]
    fn len_folds_to_element_count() {
        let prog = compile_ok("arr s = [1, 2, 3, 4, 5]\nout = len(s)");
        assert!(approx(eval(&prog, |_| 0.0), 5.0));
    }

    #[test]
    fn array_elements_are_baked_contiguously() {
        // Two tables plus a stray literal must each occupy a contiguous slice;
        // indexing the second table reads its own elements, not the first's.
        let prog = compile_ok("arr a = [1, 2]\narr b = [7, 8, 9]\nout = b[2] + a[0]");
        assert!(approx(eval(&prog, |_| 0.0), 10.0));
    }

    #[test]
    fn empty_array_is_an_error() {
        assert!(
            errors("arr e = []\nout = 0")
                .iter()
                .any(|e| e.contains("at least one element"))
        );
    }

    #[test]
    fn indexing_a_scalar_is_an_error() {
        assert!(
            errors("let x = 1\nout = x[0]")
                .iter()
                .any(|e| e.contains("not an array"))
        );
    }

    #[test]
    fn array_in_arithmetic_is_an_error() {
        assert!(
            errors("arr s = [1, 2]\nout = s + 1")
                .iter()
                .any(|e| e.contains("cannot be used directly"))
        );
    }

    #[test]
    fn len_of_non_array_is_an_error() {
        assert!(
            errors("let x = 1\nout = len(x)")
                .iter()
                .any(|e| e.contains("expected an array name"))
        );
    }

    #[test]
    fn array_name_collisions_are_errors() {
        assert!(
            errors("arr s = [1]\nlet s = 2\nout = s[0]")
                .iter()
                .any(|e| e.contains("duplicate"))
        );
        assert!(
            errors("arr sin = [1]\nout = sin[0]")
                .iter()
                .any(|e| e.contains("shadow"))
        );
    }

    #[test]
    fn array_storage_cap_is_enforced() {
        // One array of 257 elements > MAX_ARRAY_STORAGE (256).
        let body = (0..257).map(|_| "0").collect::<Vec<_>>().join(", ");
        let src = format!("arr s = [{body}]\nout = s[0]");
        assert!(errors(&src).iter().any(|e| e.contains("array storage")));
    }

    #[test]
    fn too_many_arrays_is_an_error() {
        // 17 single-element arrays > MAX_ARRAYS (16).
        let decls = (0..17)
            .map(|i| format!("arr a{i} = [0]"))
            .collect::<Vec<_>>()
            .join("\n");
        let src = format!("{decls}\nout = a0[0]");
        assert!(errors(&src).iter().any(|e| e.contains("too many arrays")));
    }

    #[test]
    fn duplicate_name_is_an_error() {
        assert!(
            errors("let x = 1\nlet x = 2\nout = x")
                .iter()
                .any(|e| e.contains("duplicate"))
        );
    }

    // ---- Phase 4 step 2a: `state` cells, assignment, `tanh` ---------------

    /// Evaluate a program over `n` blocks, filling sources via `fill` each block,
    /// against a single persistent `RegisterFile` — so state carries across blocks.
    fn eval_n(prog: &CompiledProgram, fill: impl Fn(&SourceInput) -> f32, n: usize) -> f32 {
        let sources: Vec<f32> = prog.inputs.iter().map(&fill).collect();
        let mut regs = RegisterFile::new(0, SEED);
        let ctx = EvalContext::new(CR);
        let mut last = 0.0;
        for _ in 0..n {
            last = prog.script.eval(&sources, &mut regs, &ctx);
        }
        last
    }

    #[test]
    fn state_cell_is_a_manual_accumulator() {
        // `state s` declares one cell; `s = s + velocity` accumulates across blocks.
        let prog = compile_ok("state s = 0\ns = s + velocity\nout = s");
        assert_eq!(prog.script.state_count(), 1);
        // velocity = 0.5 each block → 0.5, 1.0, 1.5 after three blocks.
        assert!(approx(eval_n(&prog, |_| 0.5, 3), 1.5));
    }

    #[test]
    fn state_read_returns_prior_value_until_assignment() {
        // Reading `s` before its assignment in the same block sees last block's
        // value (the IIR ordering guarantee): let prev = s; s = velocity; out = prev.
        let prog = compile_ok("state s = 0\nlet prev = s\ns = velocity\nout = prev");
        // Block 1: prev = 0 (cold). Block 2: prev = velocity from block 1.
        let sources: Vec<f32> = prog.inputs.iter().map(|_| 0.7).collect();
        let mut regs = RegisterFile::new(0, SEED);
        let ctx = EvalContext::new(CR);
        assert!(approx(prog.script.eval(&sources, &mut regs, &ctx), 0.0));
        assert!(approx(prog.script.eval(&sources, &mut regs, &ctx), 0.7));
    }

    #[test]
    fn state_is_stack_neutral_and_chains() {
        // Two state cells updated in sequence; the program must stay balanced.
        let prog = compile_ok("state a = 0\nstate b = 0\na = a + 1\nb = b + a\nout = b");
        assert_eq!(prog.script.state_count(), 2);
        // a: 1,2,3 ; b: 1,3,6.
        assert!(approx(eval_n(&prog, |_| 0.0, 3), 6.0));
    }

    #[test]
    fn assigning_a_non_state_is_an_error() {
        assert!(
            errors("let x = 1\nx = 2\nout = x")
                .iter()
                .any(|e| e.contains("not a `state` cell"))
        );
        assert!(
            errors("s = 1\nout = 0")
                .iter()
                .any(|e| e.contains("undeclared"))
        );
        assert!(
            errors("velocity = 1\nout = 0")
                .iter()
                .any(|e| e.contains("built-in"))
        );
    }

    #[test]
    fn state_keyword_and_nonzero_init_work_cleanly() {
        // `state` is a keyword, so it cannot be used as a `let` name at all (a
        // parse error — stronger than the reserved-identifier shadow check).
        assert!(!errors("let state = 1\nout = state").is_empty());
        // Finite non-zero constant initializers are supported and restored on reset_for.
        let prog = compile_ok("state s = 2.5 * 2\ns = s + 1\nout = s");
        assert_eq!(prog.script.state_inits()[0], 5.0);
        let mut regs = RegisterFile::new_for(&prog.script, 0, SEED);
        let ctx = EvalContext::new(CR);
        assert!(approx(prog.script.eval(&[], &mut regs, &ctx), 6.0));
        assert!(approx(prog.script.eval(&[], &mut regs, &ctx), 7.0));
        regs.reset_for(&prog.script, 0, SEED);
        assert!(approx(prog.script.eval(&[], &mut regs, &ctx), 6.0));
        // Non-constant and non-finite initializers are rejected.
        assert!(
            errors("state s = velocity\nout = s")
                .iter()
                .any(|e| e.contains("must be a constant"))
        );
        assert!(
            errors("state s = 1e38 * 10\nout = s")
                .iter()
                .any(|e| e.contains("finite"))
        );
    }

    #[test]
    fn delay_lines_causal_interpolation_reset_and_validation() {
        let src = "delay d[4]\nlet y = delay_read(d, 1)\ndelay_write(d, in)\nout = y\n";
        let prog = compile_audio_ok(src);
        assert_eq!(prog.script.delay_count(), 1);
        assert_eq!(prog.script.total_delay_samples(), 4);
        let mut regs = RegisterFile::new_for(&prog.script, 0, SEED);
        let mut history = vec![0.0f32; 4];
        let mut ws = crate::EvalWorkspace::new();
        let dt = 1.0 / 48_000.0;
        // Sample 0: tap 1 reads 0.0 (unwritten), writes 1.0.
        assert_eq!(
            prog.script
                .eval_audio_sample_with_history(&[1.0], &mut regs, dt, true, &mut history, &mut ws)
                .0,
            0.0
        );
        // Sample 1: tap 1 reads 1.0 (previous sample), writes 2.0.
        assert_eq!(
            prog.script
                .eval_audio_sample_with_history(&[2.0], &mut regs, dt, true, &mut history, &mut ws)
                .0,
            1.0
        );
        // Sample 2: tap 1 reads 2.0, writes 3.0.
        assert_eq!(
            prog.script
                .eval_audio_sample_with_history(&[3.0], &mut regs, dt, true, &mut history, &mut ws)
                .0,
            2.0
        );
        // O(1) logical reset without zeroing `history` buffer!
        regs.reset_for(&prog.script, 0, SEED);
        assert_eq!(
            prog.script
                .eval_audio_sample_with_history(&[9.0], &mut regs, dt, true, &mut history, &mut ws)
                .0,
            0.0
        );
        assert_eq!(
            prog.script
                .eval_audio_sample_with_history(&[0.0], &mut regs, dt, true, &mut history, &mut ws)
                .0,
            9.0
        );

        // Fractional tap interpolation (tap = 1.5 averages sample t-1 and t-2).
        let frac_prog =
            compile_audio_ok("delay d[4]\nlet y = delay_read(d, 1.5)\ndelay_write(d, in)\nout = y");
        let mut r2 = RegisterFile::new_for(&frac_prog.script, 0, SEED);
        let mut h2 = vec![0.0f32; 4];
        let _ = frac_prog.script.eval_audio_sample_with_history(
            &[10.0],
            &mut r2,
            dt,
            true,
            &mut h2,
            &mut ws,
        );
        let _ = frac_prog.script.eval_audio_sample_with_history(
            &[20.0],
            &mut r2,
            dt,
            true,
            &mut h2,
            &mut ws,
        );
        let interp = frac_prog
            .script
            .eval_audio_sample_with_history(&[0.0], &mut r2, dt, true, &mut h2, &mut ws)
            .0;
        assert!(approx(interp, 15.0));

        // Validation: non-audio rejected, unwritten rejected, duplicate write rejected, cap enforced.
        assert!(
            errors("delay d[4]\nout = 0")
                .iter()
                .any(|e| e.contains("audio-rate"))
        );
        let audio_opts = CompileOptions {
            audio_rate: true,
            control_rate: 48_000.0,
            ..CompileOptions::default()
        };
        assert!(
            compile("delay d[4]\nout = delay_read(d, 1)", &audio_opts)
                .1
                .iter()
                .any(|d| d.message.contains("never written"))
        );
        assert!(
            compile(
                "delay d[4]\ndelay_write(d, in)\ndelay_write(d, in)\nout = delay_read(d, 1)",
                &audio_opts
            )
            .1
            .iter()
            .any(|d| d.message.contains("once per sample"))
        );
        assert!(
            compile(
                "delay d[20000]\ndelay_write(d, in)\nout = delay_read(d, 1)",
                &audio_opts
            )
            .1
            .iter()
            .any(|d| d.message.contains("positive integer constant"))
        );
        // Formatter round-trips delay declarations and delay_write statements.
        let formatted = crate::fmt::format(src).unwrap();
        assert_eq!(
            formatted,
            "delay d[4]\n\nlet y = delay_read(d, 1)\ndelay_write(d, in)\n\nout = y\n"
        );
        assert_eq!(crate::fmt::format(&formatted).unwrap(), formatted);
    }

    #[test]
    fn state_counts_against_the_cap() {
        // 16 state cells is exactly MAX_STATE; a 17th overflows.
        let ok = (0..16)
            .map(|i| format!("state s{i} = 0"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            compile(&format!("{ok}\nout = s0"), &CompileOptions::default())
                .0
                .is_some()
        );
        let over = (0..17)
            .map(|i| format!("state s{i} = 0"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            errors(&format!("{over}\nout = s0"))
                .iter()
                .any(|e| e.contains("too much state"))
        );
    }

    #[test]
    fn tanh_folds_and_evaluates() {
        // Stateless builtin: a constant argument folds at compile time.
        assert!(approx(eval(&compile_ok("out = tanh(0)"), |_| 0.0), 0.0));
        // Dynamic argument evaluates at runtime: tanh(velocity).
        let prog = compile_ok("out = tanh(velocity)");
        assert!(approx(eval(&prog, |_| 1.0), 1.0_f32.tanh()));
        // `tanh` is reserved (cannot be shadowed).
        assert!(
            errors("let tanh = 1\nout = 0")
                .iter()
                .any(|e| e.contains("shadow"))
        );
    }

    // ---- Phase 4 step 2b: audio-rate grammar ------------------------------

    fn audio_opts() -> CompileOptions {
        CompileOptions {
            audio_rate: true,
            ..CompileOptions::default()
        }
    }

    fn compile_audio_ok(src: &str) -> CompiledProgram {
        let (prog, diags) = compile(src, &audio_opts());
        let errs: Vec<_> = diags.iter().filter(|d| d.is_error()).collect();
        assert!(errs.is_empty(), "unexpected errors: {errs:?}");
        prog.expect("a compiled audio program")
    }

    fn audio_errors(src: &str) -> Vec<String> {
        compile(src, &audio_opts())
            .1
            .into_iter()
            .filter(Diagnostic::is_error)
            .map(|d| d.message)
            .collect()
    }

    #[test]
    fn audio_sources_are_gated_behind_audio_rate() {
        // In a control-rate script the audio identifiers are reserved-but-unusable.
        for name in ["in", "in_l", "in_r"] {
            assert!(
                errors(&format!("out = {name}"))
                    .iter()
                    .any(|e| e.contains("audio-rate")),
                "`{name}` should be control-rate-rejected"
            );
        }
        assert!(
            errors("out = first_sample")
                .iter()
                .any(|e| e.contains("audio-rate"))
        );
        // At audio rate they compile to the right source kinds.
        let prog = compile_audio_ok("out = in_l + in_r * first_sample");
        assert!(
            prog.inputs
                .contains(&SourceInput::AudioIn(AudioInputChannel::Left))
        );
        assert!(
            prog.inputs
                .contains(&SourceInput::AudioIn(AudioInputChannel::Right))
        );
        assert!(
            prog.inputs
                .contains(&SourceInput::Context(Context::FirstSample))
        );
        // `in` aliases the left channel.
        let mono = compile_audio_ok("out = in");
        assert!(
            mono.inputs
                .contains(&SourceInput::AudioIn(AudioInputChannel::Left))
        );
    }

    #[test]
    fn multi_out_is_gated_and_emits_store_audio_out() {
        // Control-rate rejects channel outputs.
        assert!(
            errors("out.left = velocity")
                .iter()
                .any(|e| e.contains("audio-rate"))
        );
        // Audio-rate emits StoreOut(0) and StoreOut(1).
        let prog = compile_audio_ok("out.left = in_l\nout.right = in_r");
        assert!(
            prog.script
                .code()
                .iter()
                .any(|op| matches!(op, RegOp::StoreOut { slot: 0, .. }))
        );
        assert!(
            prog.script
                .code()
                .iter()
                .any(|op| matches!(op, RegOp::StoreOut { slot: 1, .. }))
        );
        // Mixing mono and channel, or duplicating a channel, is an error.
        assert!(
            audio_errors("out = in\nout.left = in")
                .iter()
                .any(|e| e.contains("not both"))
        );
        assert!(
            audio_errors("out.left = in\nout.left = in")
                .iter()
                .any(|e| e.contains("duplicate"))
        );
    }

    #[test]
    fn audio_waveshaper_round_trips_through_eval_block() {
        use crate::eval::{AudioBindings, AudioBlockInputs, AudioBlockOutputs, NoteFrequencyRange};
        // Compile a real audio DSP program and run it through eval_block, building
        // the per-sample bindings from the compiled input list (as the module will).
        let prog = compile_audio_ok("out = tanh(in * 4)");
        let drive_reg = prog
            .inputs
            .iter()
            .position(|i| *i == SourceInput::AudioIn(AudioInputChannel::Left))
            .expect("an `in` source register") as u16;
        let bindings = AudioBindings {
            in_left: Some(crate::eval::ScriptRegister::new(drive_reg)),
            ..Default::default()
        };

        let input: Vec<f32> = vec![0.0, 0.1, -0.2, 0.5];
        let mut sources = vec![0.0; prog.inputs.len()];
        let mut regs = RegisterFile::new(0, SEED);
        let mut l = vec![0.0; input.len()];
        let mut r = vec![0.0; input.len()];
        let inputs = AudioBlockInputs {
            in_left: &input,
            in_right: &input,
            note_hz: NoteFrequencyRange::default(),
            first_block: true,
        };
        let mut outputs = AudioBlockOutputs {
            left: &mut l,
            right: &mut r,
        };
        prog.script
            .eval_block(
                &mut sources,
                &bindings,
                &inputs,
                &mut outputs,
                &mut regs,
                &EvalContext::audio(48_000.0),
            )
            .unwrap();
        for i in 0..input.len() {
            let expected = (input[i] * 4.0).tanh();
            assert!(approx(l[i], expected), "sample {i}: {} != {expected}", l[i]);
            assert!(approx(r[i], expected), "mono duplicated to right");
        }
    }

    #[test]
    fn audio_param_smooth_runs_per_sample() {
        use crate::eval::{AudioBindings, AudioBlockInputs, AudioBlockOutputs, NoteFrequencyRange};

        // Exactly the dialect the app installs an AudioScript with: `audio_rate`
        // plus the *default* control rate, since no caller knows the device rate
        // at compile time. The smoothing must still honor the requested 1 ms.
        let opts = CompileOptions {
            audio_rate: true,
            ..CompileOptions::default()
        };
        let (prog, diags) = compile("param drive = 1\nout = smooth(drive, 1ms)", &opts);
        assert!(
            diags.iter().all(|d| !d.is_error()),
            "unexpected errors: {diags:?}"
        );
        let prog = prog.expect("a compiled audio program");
        let drive_reg = prog
            .inputs
            .iter()
            .position(|input| matches!(input, SourceInput::LocalParam(_)))
            .expect("the drive param source register");
        let sr_reg = prog
            .inputs
            .iter()
            .position(|input| matches!(input, SourceInput::Context(Context::Sr)))
            .expect("the audio-rate alpha reads `sr`");
        const SR: f32 = 48_000.0;
        let mut sources = vec![0.0; prog.inputs.len()];
        sources[drive_reg] = 1.0;
        sources[sr_reg] = SR;
        let mut regs = RegisterFile::new(0, SEED);
        // One millisecond of samples: a 1 ms time constant must land on 1-1/e.
        let n = (SR / 1000.0) as usize;
        let mut left = vec![0.0; n];
        let mut right = vec![0.0; n];
        let inputs = AudioBlockInputs {
            in_left: &[],
            in_right: &[],
            note_hz: NoteFrequencyRange::default(),
            first_block: true,
        };
        let mut outputs = AudioBlockOutputs {
            left: &mut left,
            right: &mut right,
        };

        prog.script
            .eval_block(
                &mut sources,
                &AudioBindings::default(),
                &inputs,
                &mut outputs,
                &mut regs,
                &EvalContext::audio(SR),
            )
            .unwrap();

        assert!(left[0] > 0.0 && left[0] < 1.0);
        assert!(left.windows(2).all(|pair| pair[1] > pair[0]));
        assert_eq!(right, left);
        // The whole point of the audio dialect: alpha is derived from `sr`, not
        // from the block-rate `cr`, so after one time constant the one-pole has
        // covered 1-1/e ≈ 0.632 — not the ~1.0 a control-rate alpha would give.
        let one_tau = left[n - 1];
        assert!(
            (one_tau - 0.632).abs() < 0.01,
            "1 ms of a 1 ms smooth should reach ~0.632, got {one_tau}"
        );
    }

    #[test]
    fn delay_contextual_syntax_preserves_module_addresses_and_eval_block_history() {
        use crate::eval::{
            AudioBindings, AudioBlockInputs, AudioBlockOutputs, AudioBlockState,
            NoteFrequencyRange, ScriptRegister,
        };
        use crate::storage::AudioBlockError;

        // `delay` remains usable as a module address (`delay-1.out`) and variable name.
        let addr_prog = compile_ok("src d = delay-1.out\nout = d");
        assert_eq!(
            addr_prog.inputs,
            vec![SourceInput::Module {
                module: "delay".to_owned(),
                instance: 1,
                member: "out".to_owned(),
            }]
        );
        let var_prog = compile_ok("let delay = 0.75\nout = delay");
        assert!(approx(eval(&var_prog, |_| 0.0), 0.75));

        // Large-magnitude Euclidean remainder, wrap, fold (including nonzero `lo`), and table_wrap remain exact.
        let big = 2.0_f32.powi(60); // 2^60 ≡ 1 (mod 3), 2^60 ≡ 4 (mod 6)
        let p_mod = compile_ok("out = mod(velocity, 3)");
        assert_eq!(eval(&p_mod, |_| big), 1.0);
        let p_wrap = compile_ok("out = wrap(velocity, 0, 3)");
        assert_eq!(eval(&p_wrap, |_| big), 1.0);
        let p_wrap_nz = compile_ok("out = wrap(velocity, 1, 4)");
        assert_eq!(eval(&p_wrap_nz, |_| big), 1.0);
        let p_fold = compile_ok("out = fold(velocity, 0, 3)");
        assert_eq!(eval(&p_fold, |_| big), 2.0); // 2^60 mod 6 = 4 -> 3 - (4 - 3) = 2
        let p_fold_nz = compile_ok("out = fold(velocity, 1, 4)");
        assert_eq!(eval(&p_fold_nz, |_| big), 4.0); // (2^60 - 1) mod 6 = 3 -> 1 + 3 = 4
        let p_wrap_big_hi = compile_ok("out = wrap(-1, -2, velocity)");
        assert_eq!(eval(&p_wrap_big_hi, |_| big), -1.0);
        let p_fold_big_hi = compile_ok("out = fold(-1, -2, velocity)");
        assert_eq!(eval(&p_fold_big_hi, |_| big), -1.0);
        let p_tw = compile_ok("arr t = [10, 20, 30]\nout = table_wrap(t, velocity)");
        assert_eq!(eval(&p_tw, |_| big), 20.0); // 2^60 mod 3 = 1 -> t[1] = 20

        // Public `eval_block` rejects delay-bearing scripts without history,
        // while `eval_block_with_history` preserves delay history across blocks.
        let prog = compile_audio_ok(
            "delay d[4]\nlet tap = delay_read(d, 1)\ndelay_write(d, in)\nout = tap",
        );
        let bindings = AudioBindings {
            in_left: Some(ScriptRegister::new(0)),
            ..Default::default()
        };
        let mut sources = vec![0.0; prog.inputs.len()];
        let mut regs = RegisterFile::new_for(&prog.script, 0, SEED);
        let mut l = vec![0.0; 2];
        let mut r = vec![0.0; 2];
        let inputs0 = AudioBlockInputs {
            in_left: &[1.0, 2.0],
            in_right: &[1.0, 2.0],
            note_hz: NoteFrequencyRange::default(),
            first_block: true,
        };
        let mut outputs = AudioBlockOutputs {
            left: &mut l,
            right: &mut r,
        };
        assert_eq!(
            prog.script.eval_block(
                &mut sources,
                &bindings,
                &inputs0,
                &mut outputs,
                &mut regs,
                &EvalContext::audio(48_000.0),
            ),
            Err(AudioBlockError::InsufficientDelayHistory {
                required: 4,
                provided: 0,
            })
        );

        let mut history = vec![0.0_f32; prog.script.total_delay_samples()];
        let mut state = AudioBlockState {
            regs: &mut regs,
            history: &mut history,
        };
        prog.script
            .eval_block_with_history(
                &mut sources,
                &bindings,
                &inputs0,
                &mut outputs,
                &mut state,
                &EvalContext::audio(48_000.0),
            )
            .unwrap();
        assert_eq!(outputs.left, &[0.0, 1.0]);
        assert_eq!(outputs.right, &[0.0, 1.0]);

        // Second block observes sample 2.0 committed at the end of block 0!
        let inputs1 = AudioBlockInputs {
            in_left: &[3.0, 4.0],
            in_right: &[3.0, 4.0],
            note_hz: NoteFrequencyRange::default(),
            first_block: false,
        };
        prog.script
            .eval_block_with_history(
                &mut sources,
                &bindings,
                &inputs1,
                &mut outputs,
                &mut state,
                &EvalContext::audio(48_000.0),
            )
            .unwrap();
        assert_eq!(l, vec![2.0, 3.0]);
        assert_eq!(r, vec![2.0, 3.0]);
    }

    // ---- Phase 7 B1: `note_event` dialect ---------------------------------

    fn note_opts() -> CompileOptions {
        CompileOptions {
            note_event: true,
            ..CompileOptions::default()
        }
    }

    fn compile_note_ok(src: &str) -> CompiledProgram {
        let (prog, diags) = compile(src, &note_opts());
        let errs: Vec<_> = diags.iter().filter(|d| d.is_error()).collect();
        assert!(errs.is_empty(), "unexpected errors: {errs:?}");
        prog.expect("a compiled note-event program")
    }

    fn note_errors(src: &str) -> Vec<String> {
        compile(src, &note_opts())
            .1
            .into_iter()
            .filter(Diagnostic::is_error)
            .map(|d| d.message)
            .collect()
    }

    /// Compile+run a note-event program, filling each source via `fill`.
    fn eval_note(prog: &CompiledProgram, fill: impl Fn(&SourceInput) -> f32) -> NoteOutputs {
        let sources: Vec<f32> = prog.inputs.iter().map(fill).collect();
        let mut regs = RegisterFile::new(0, SEED);
        prog.script.eval_note(&sources, &mut regs)
    }

    #[test]
    fn note_event_transposes_pitch_and_passes_the_rest_through() {
        // (a) `out.pitch = note_pitch + 12` → pitch Some(+12), others None.
        let prog = compile_note_ok("out.pitch = note_pitch + 12");
        assert_eq!(prog.inputs, vec![SourceInput::NoteField(NoteField::Pitch)]);
        let outs = eval_note(&prog, |inp| match inp {
            SourceInput::NoteField(NoteField::Pitch) => 60.0,
            _ => 0.0,
        });
        assert_eq!(outs.pitch, Some(72.0));
        assert_eq!(outs.vel, None);
        assert_eq!(outs.dur, None);
        assert_eq!(outs.gate, None);
    }

    #[test]
    fn note_event_reads_note_vel_and_a_value_input() {
        // (b) `out.vel = note_vel * (0.5 + 0.5 * in1)` reads note_vel and in1.
        let prog = compile_note_ok("out.vel = note_vel * (0.5 + 0.5 * in1)");
        assert!(
            prog.inputs
                .contains(&SourceInput::NoteField(NoteField::Vel))
        );
        assert!(prog.inputs.contains(&SourceInput::NoteInput(0)));
        // note_vel = 0.8, in1 = 1.0 → 0.8 * (0.5 + 0.5) = 0.8.
        let outs = eval_note(&prog, |inp| match inp {
            SourceInput::NoteField(NoteField::Vel) => 0.8,
            SourceInput::NoteInput(0) => 1.0,
            _ => 0.0,
        });
        assert!(outs.vel.is_some_and(|v| approx(v, 0.8)));
        // in1 = -1 → 0.8 * (0.5 - 0.5) = 0.
        let muted = eval_note(&prog, |inp| match inp {
            SourceInput::NoteField(NoteField::Vel) => 0.8,
            SourceInput::NoteInput(0) => -1.0,
            _ => 0.0,
        });
        assert!(muted.vel.is_some_and(|v| approx(v, 0.0)));
        assert_eq!(muted.pitch, None);
    }

    #[test]
    fn note_event_in1_through_in4_map_to_indices_0_through_3() {
        let prog = compile_note_ok("out.pitch = in1 + in2 + in3 + in4");
        for idx in 0u8..4 {
            assert!(
                prog.inputs.contains(&SourceInput::NoteInput(idx)),
                "missing in{}",
                idx + 1
            );
        }
    }

    #[test]
    fn note_event_unwritten_fields_are_none() {
        // (c) pass-through: writing only `out.gate` leaves the rest None.
        let prog = compile_note_ok("out.gate = 1");
        let outs = eval_note(&prog, |_| 0.0);
        assert_eq!(outs.gate, Some(1.0));
        assert_eq!(outs.pitch, None);
        assert_eq!(outs.vel, None);
        assert_eq!(outs.dur, None);
    }

    #[test]
    fn note_event_identifiers_error_without_the_dialect() {
        // (d) note_event reads/writes are errors when note_event = false.
        for name in ["note_pitch", "note_vel", "note_dur", "tick", "in1", "in4"] {
            assert!(
                errors(&format!("out = {name}"))
                    .iter()
                    .any(|e| e.contains("note-event")),
                "`{name}` should be rejected in a control-rate script"
            );
        }
        assert!(
            errors("out.pitch = 60")
                .iter()
                .any(|e| e.contains("note-event")),
            "`out.pitch` should be rejected in a control-rate script"
        );
    }

    #[test]
    fn note_event_rejects_audio_channels_and_bare_out() {
        // (e) `out.left` is a compile error in a note_event (non-audio) script.
        assert!(
            note_errors("out.left = 1")
                .iter()
                .any(|e| e.contains("audio-rate")),
            "`out.left` must be rejected in a note-event script"
        );
        // A bare mono `out` has no meaning in the note-event dialect.
        assert!(
            note_errors("out = note_pitch")
                .iter()
                .any(|e| e.contains("not a bare")),
            "a bare `out` must be rejected in a note-event script"
        );
    }

    #[test]
    fn note_event_names_reserved_only_in_note_event_dialect() {
        // In a note-event script the note identifiers cannot be shadowed…
        for name in ["note_pitch", "note_vel", "note_dur", "tick", "in1"] {
            assert!(
                note_errors(&format!("let {name} = 1\nout.pitch = 0"))
                    .iter()
                    .any(|e| e.contains("shadow")),
                "`{name}` must be reserved inside a note-event script"
            );
            // …but in every OTHER dialect they are ordinary bindable identifiers,
            // so pre-existing mod-matrix/audio scripts using them keep compiling
            // (regression fix: they were briefly reserved in all dialects).
            assert!(
                errors(&format!("let {name} = 1\nout = {name}")).is_empty(),
                "`{name}` must be bindable in a control-rate script"
            );
        }
    }

    #[test]
    fn note_event_rejects_engine_graph_sources() {
        // Macros, context vars, and module references are engine-graph modulation
        // sources with no meaning in a per-event note script — they must be a
        // compile error, not a silent runtime 0.
        for (src, kind) in [
            ("out.vel = note_vel * velocity", "macro"),
            ("out.vel = note_vel * tempo", "context var"),
            (
                "src x = lfo-1.out\nout.pitch = note_pitch + x",
                "module ref",
            ),
        ] {
            assert!(
                note_errors(src)
                    .iter()
                    .any(|e| e.contains("not available in a note-event")
                        || e.contains("module references are not available")),
                "note-event {kind} must be rejected: {src}"
            );
        }
    }

    #[test]
    fn note_event_duplicate_field_is_an_error() {
        assert!(
            note_errors("out.pitch = 1\nout.pitch = 2")
                .iter()
                .any(|e| e.contains("duplicate"))
        );
    }

    // ---- control-ports dialect (the `Script` module) ----------------------

    fn cp_opts() -> CompileOptions {
        CompileOptions {
            control_ports: true,
            ..CompileOptions::default()
        }
    }

    fn compile_cp_ok(src: &str) -> CompiledProgram {
        let (prog, diags) = compile(src, &cp_opts());
        let errs: Vec<_> = diags.iter().filter(|d| d.is_error()).collect();
        assert!(errs.is_empty(), "unexpected errors: {errs:?}");
        prog.expect("a compiled control-ports program")
    }

    fn cp_errors(src: &str) -> Vec<String> {
        compile(src, &cp_opts())
            .1
            .iter()
            .filter(|d| d.is_error())
            .map(|d| d.message.clone())
            .collect()
    }

    /// Run a compiled control-ports program's `eval_multi`, filling each source
    /// register from `fill` (`in1..in4` arrive as `SourceInput::ControlIn`).
    fn eval_cp(prog: &CompiledProgram, fill: impl Fn(&SourceInput) -> f32) -> [Option<f32>; 4] {
        let sources: Vec<f32> = prog.inputs.iter().map(&fill).collect();
        let mut regs = RegisterFile::new(0, SEED);
        prog.script
            .eval_multi(&sources, &mut regs, &EvalContext::new(CR))
    }

    #[test]
    fn control_ports_out_emit_store_out_slots() {
        // out1..out4 map to StoreOut(0..3).
        let prog = compile_cp_ok("out1 = 0.1\nout2 = 0.2\nout3 = 0.3\nout4 = 0.4");
        for slot in 0u8..4 {
            assert!(
                prog.script
                    .code()
                    .iter()
                    .any(|op| matches!(op, RegOp::StoreOut { slot: s, .. } if *s == slot)),
                "missing StoreOut({slot})"
            );
        }
    }

    #[test]
    fn control_ports_in_reads_control_in_registers() {
        let prog = compile_cp_ok("out1 = in1 * in2\nout2 = in3 + in4");
        for idx in 0u8..4 {
            assert!(
                prog.inputs.contains(&SourceInput::ControlIn(idx)),
                "missing in{}",
                idx + 1
            );
        }
        // in1=0.5, in2=0.4, in3=0.25, in4=0.1 → out1=0.2, out2=0.35; out3/out4 None.
        let outs = eval_cp(&prog, |inp| match inp {
            SourceInput::ControlIn(0) => 0.5,
            SourceInput::ControlIn(1) => 0.4,
            SourceInput::ControlIn(2) => 0.25,
            SourceInput::ControlIn(3) => 0.1,
            _ => 0.0,
        });
        assert!(outs[0].is_some_and(|v| approx(v, 0.2)));
        assert!(outs[1].is_some_and(|v| approx(v, 0.35)));
        assert_eq!(outs[2], None);
        assert_eq!(outs[3], None);
    }

    #[test]
    fn control_ports_bare_out_is_out1() {
        // A bare `out` yields slot 0 (out1) via the eval_multi fallback.
        let prog = compile_cp_ok("out = velocity * 0.5");
        let outs = eval_cp(&prog, |_| 1.0);
        assert!(outs[0].is_some_and(|v| approx(v, 0.5)));
        assert_eq!(outs[1], None);
        // `out` and `out1` are the same port — writing both is an error.
        assert!(
            cp_errors("out = 1\nout1 = 2")
                .iter()
                .any(|e| e.contains("same port"))
        );
    }

    #[test]
    fn control_ports_one_program_shares_locals_across_outputs() {
        // One program computes a value once and feeds it to several outputs (the
        // in-module chaining the 8-slot rack used to need `scr-1.out1` plumbing for).
        let prog = compile_cp_ok("let p = in1 * 2\nout1 = p\nout2 = p + 1");
        let outs = eval_cp(&prog, |inp| match inp {
            SourceInput::ControlIn(0) => 0.3,
            _ => 0.0,
        });
        assert!(outs[0].is_some_and(|v| approx(v, 0.6)));
        assert!(outs[1].is_some_and(|v| approx(v, 1.6)));
    }

    #[test]
    fn control_ports_numbered_ports_gated_to_the_dialect() {
        // out1/in1 are control-ports-only: rejected in a control-rate `scr` script.
        assert!(
            errors("out1 = 0")
                .iter()
                .any(|e| e.contains("control-ports"))
        );
        assert!(
            errors("out = in1")
                .iter()
                .any(|e| e.contains("note-event or control-ports"))
        );
        // Conversely, audio channels / note fields are rejected in control-ports.
        assert!(
            cp_errors("out.left = 0")
                .iter()
                .any(|e| e.contains("audio-rate"))
        );
    }

    #[test]
    fn control_ports_reject_past_the_ceiling() {
        assert!(
            cp_errors("out5 = 0")
                .iter()
                .any(|e| e.contains("max 4 CV outputs"))
        );
        assert!(
            cp_errors("out = in5")
                .iter()
                .any(|e| e.contains("max 4 CV inputs"))
        );
    }

    #[test]
    fn control_ports_port_names_are_reserved_only_in_this_dialect() {
        // in1..in4 / out1..out4 cannot be shadowed in a control-ports script…
        assert!(
            cp_errors("let in1 = 1\nout = in1")
                .iter()
                .any(|e| e.contains("shadow"))
        );
        assert!(
            cp_errors("let out1 = 1\nout = 0")
                .iter()
                .any(|e| e.contains("shadow"))
        );
        // …but `in1` stays an ordinary bindable local in a control-rate `scr` script.
        assert!(errors("let in1 = 1\nout = in1").is_empty());
    }

    // ---- `param` knob declarations ----------------------------------------

    #[test]
    fn param_declares_a_knob_read_as_a_local_param() {
        let prog = compile_cp_ok("param drive = 0.5\nout1 = in1 * drive");
        assert_eq!(prog.params.len(), 1);
        let d = &prog.params[0];
        assert_eq!(d.name(), "drive");
        assert!(approx(d.default, 0.5));
        assert!(approx(d.min, 0.0) && approx(d.max, 1.0));
        assert_eq!(d.label, None);
        assert_eq!(d.tooltip, None);
        // The body reads it as a LocalParam source register.
        assert!(
            prog.inputs
                .iter()
                .any(|i| matches!(i, SourceInput::LocalParam(n) if *n == d.name))
        );
    }

    #[test]
    fn param_range_label_and_tooltip_parse() {
        let prog = compile_cp_ok(
            "param cutoff = 1000 [20, 20000] \"Cutoff\" \"filter cutoff\"\nout1 = cutoff",
        );
        let d = &prog.params[0];
        assert!(approx(d.default, 1000.0));
        assert!(approx(d.min, 20.0) && approx(d.max, 20000.0));
        assert_eq!(d.label.as_deref(), Some("Cutoff"));
        assert_eq!(d.tooltip.as_deref(), Some("filter cutoff"));
    }

    #[test]
    fn param_unit_clause_parses() {
        // Full form: range + strings + `unit hz`.
        let prog = compile_cp_ok(
            "param cutoff = 1000 [20, 20000] \"Cutoff\" \"tip\" unit hz\nout1 = cutoff",
        );
        assert_eq!(prog.params[0].unit, crate::unit::ParameterUnit::Hertz);
        // `unit` works with no label/tooltip too.
        let bare = compile_cp_ok("param drive = 0.5 unit db\nout1 = drive");
        assert_eq!(bare.params[0].unit, crate::unit::ParameterUnit::Decibels);
        // An unrecognized token is simply unitless (forward-compatible), not an error.
        let unknown = compile_cp_ok("param x = 0.5 unit wat\nout1 = x");
        assert_eq!(unknown.params[0].unit, crate::unit::ParameterUnit::None);
        // No clause → None.
        let none = compile_cp_ok("param y = 0.5\nout1 = y");
        assert_eq!(none.params[0].unit, crate::unit::ParameterUnit::None);
    }

    #[test]
    fn param_is_gated_to_script_modules() {
        // A plain control-rate `scr` script has no knobs.
        assert!(
            errors("param drive = 0.5\nout = drive")
                .iter()
                .any(|e| e.contains("only available in a Script or AudioScript"))
        );
        // Both the audio-rate and control-ports dialects allow it.
        assert_eq!(
            compile_audio_ok("param drive = 0.5\nout = in * drive")
                .params
                .len(),
            1
        );
    }

    #[test]
    fn param_default_and_range_must_be_constant() {
        assert!(
            cp_errors("param drive = velocity\nout1 = drive")
                .iter()
                .any(|e| e.contains("must be a constant"))
        );
        assert!(
            cp_errors("param drive = 0.5 [velocity, 1]\nout1 = drive")
                .iter()
                .any(|e| e.contains("bounds must be constants"))
        );
    }

    #[test]
    fn duplicate_param_name_is_an_error() {
        assert!(
            cp_errors("param drive = 0.1\nparam drive = 0.2\nout1 = drive")
                .iter()
                .any(|e| e.contains("duplicate"))
        );
    }

    #[test]
    fn param_count_is_capped() {
        let decls = (0..=SCRIPT_MAX_PARAMS)
            .map(|i| format!("param p{i} = 0"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            cp_errors(&format!("{decls}\nout1 = p0"))
                .iter()
                .any(|e| e.contains("too many params"))
        );
    }

    #[test]
    fn rate_bound_audio_admission_matches_generic_audio_limits() {
        let generic_opts = CompileOptions {
            audio_rate: true,
            control_rate: 48_000.0,
            ..CompileOptions::default()
        };

        // 1. Source cap: 31 params + `in` = 32 sources; generic audio `lag(in, 5ms)`
        //    requires a 33rd source (`Context::Sr`), so rate-bound must also refuse.
        let mut src_32 = String::new();
        for i in 0..31 {
            src_32.push_str(&format!("param p{i} = 0\n"));
        }
        let sum: String = (0..31)
            .map(|i| format!("p{i}"))
            .collect::<Vec<_>>()
            .join(" + ");
        src_32.push_str(&format!("out = lag(in, 5ms) + {sum}\n"));
        let (gen_prog, gen_diags) = compile(&src_32, &generic_opts);
        let (rb_prog, _, rb_diags) = compile_rate_bound_audio_with_ast(&src_32, 48_000.0);
        assert!(gen_prog.is_none());
        assert!(rb_prog.is_none());
        assert!(
            gen_diags
                .iter()
                .any(|d| d.message.contains("too many sources"))
        );
        assert!(
            rb_diags
                .iter()
                .any(|d| d.message.contains("too many sources"))
        );

        // 2. Instruction cap: enough constant-time lags + shallow arithmetic to
        //    exceed MAX_INSTRUCTIONS (256) generically while fitting after
        //    rate-bound specialization (10 lags save 60 ops).
        let mut big = String::from("let x = in\n");
        for i in 0..10 {
            big.push_str(&format!("let s{i} = lag(x, 5ms)\n"));
        }
        // Keep each expression shallow (< 64 tree depth) using 3 balanced sums.
        for k in 0..3 {
            let mut sum = String::from("x");
            for _ in 0..25 {
                sum.push_str(" + x");
            }
            big.push_str(&format!("let a{k} = {sum}\n"));
        }
        big.push_str("out = s0 + s1 + s2 + s3 + s4 + s5 + s6 + s7 + s8 + s9 + a0 + a1 + a2\n");
        let (gen_prog, gen_diags) = compile(&big, &generic_opts);
        let (rb_prog, _, rb_diags) = compile_rate_bound_audio_with_ast(&big, 48_000.0);
        assert!(
            gen_prog.is_none()
                && gen_diags
                    .iter()
                    .any(|d| d.message.contains("script is too complex")),
            "fixture must exceed generic instruction cap: {gen_diags:?}"
        );
        assert!(
            rb_prog.is_none()
                && rb_diags
                    .iter()
                    .any(|d| d.message.contains("script is too complex")),
            "rate-bound must refuse identically to generic audio: {rb_diags:?}"
        );

        // 3. Stack-depth cap: 31 nested `lerp(0, 1, ... lag(in, 5ms))` reaches
        //    stack depth 65 in generic audio compilation (62 + `in` + `-1/t` + `sr`)
        //    vs 64 after specialization; rate-bound must also refuse.
        let deep_lag = format!(
            "out = {}lag(in, 5ms){}",
            "lerp(0, 1, ".repeat(31),
            ")".repeat(31)
        );
        let (gen_prog, gen_diags) = compile(&deep_lag, &generic_opts);
        let (rb_prog, _, rb_diags) = compile_rate_bound_audio_with_ast(&deep_lag, 48_000.0);
        assert!(
            gen_prog.is_none()
                && gen_diags
                    .iter()
                    .any(|d| d.message.contains("exceeds evaluation stack depth")),
            "fixture must exceed generic stack cap: {gen_diags:?}"
        );
        assert!(
            rb_prog.is_none()
                && rb_diags
                    .iter()
                    .any(|d| d.message.contains("exceeds evaluation stack depth")),
            "rate-bound must refuse identically at stack cap: {rb_diags:?}"
        );
    }
}

#[cfg(test)]
mod storage_tests {
    use super::*;
    #[test]
    fn portable_entrypoint_keeps_resource_errors_distinct_from_compilation_diagnostics() {
        let output = compile_note_portable_with_parser("out.vel = 1", |_| {
            Err(PortableScriptStorageError::Allocation(
                "injected parser input",
            ))
        });
        assert!(matches!(
            output,
            Err(PortableScriptStorageError::Allocation(
                "injected parser input"
            ))
        ));
        let (program, diags) = compile_note_portable("out.vel = missing").unwrap();
        assert!(program.is_none());
        assert!(diags.iter().any(Diagnostic::is_error));
        let (program, diags) =
            compile_note_portable_with_parser(&" ".repeat(MAX_SOURCE_LEN + 1), |_| {
                panic!("oversized source must not enter lexer")
            })
            .unwrap();
        assert!(program.is_none());
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.starts_with("script is too long"));
    }
}

#[cfg(test)]
#[path = "compiler_original.rs"]
mod original;

#[cfg(test)]
#[path = "compiler_storage_tests.rs"]
mod compiler_storage_tests;
