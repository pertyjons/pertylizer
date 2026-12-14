//! YAMS bytecode — the real-time instruction set and the immutable
//! [`CompiledScript`] the audio thread evaluates.
//!
//! A YAMS program compiles to a flat `Vec<Op>` for a **stack machine**: a
//! straight-line sequence (no loops, no recursion) over a fixed value stack, so
//! evaluation is a single `for` loop with O(1) call-stack depth (decision #8).
//! The non-RT compiler lives in `synth_script`; this crate holds only the type
//! the engine runs.

// ---- caps (decision #8; raisable later — only lowering is breaking) --------

/// Maximum bytecode length. With no loops/recursion this is the exact
/// worst-case instruction count, so the cap is a compile-time length gate.
pub const MAX_INSTRUCTIONS: usize = 256;
/// Maximum number of `src` source registers a script may read.
pub const MAX_SOURCES: usize = 32;
/// Maximum number of persistent per-voice state cells.
pub const MAX_STATE: usize = 16;
/// Maximum number of transient local (scratch) slots.
pub const MAX_LOCALS: usize = 16;
/// Maximum value-stack depth.
pub const MAX_STACK: usize = 64;
/// Maximum expression nesting depth (bounds the compiler's lowering recursion).
pub const MAX_NESTING_DEPTH: usize = 32;
/// Maximum source-text length in bytes.
pub const MAX_SOURCE_LEN: usize = 4096;
/// Maximum number of `arr` const-table declarations in one script.
pub const MAX_ARRAYS: usize = 16;
/// Maximum total element storage across all `arr` declarations (f32 slots).
pub const MAX_ARRAY_STORAGE: usize = 256;
/// Maximum number of user-declared `param` knobs one script module may expose.
/// A fixed ceiling (array-backed knob store) so `set_script` remaps the store in
/// place with no audio-thread allocation; declaring a 33rd `param` is a compile
/// error naming this cap. Invisible in the GUI/save/MCP surface — the descriptor
/// lists only the declared knobs, never 32 empty ones.
pub const SCRIPT_MAX_PARAMS: usize = 32;

/// A built-in stateless function. Arity is fixed per function; the evaluator
/// pops that many operands (last argument on top) and pushes one result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    Abs,
    Sign,
    Min,
    Max,
    Clamp,
    Floor,
    Ceil,
    Round,
    Trunc,
    Quantize,
    Pow,
    Sqrt,
    Exp,
    Log,
    Sin,
    Cos,
    Tan,
    Atan,
    Atan2,
    /// Hyperbolic tangent — the canonical soft-clip / saturation curve for
    /// audio-rate waveshaping (`out = tanh(in * drive)`).
    Tanh,
    Lerp,
    Smoothstep,
    Sigmoid,
    Gauss,
    Semis,
    Mtof,
    /// `x * 0.5 + 0.5` — map a bipolar `[-1, 1]` signal to unipolar `[0, 1]`.
    Unipolar,
    /// `x * 2 - 1` — map a unipolar `[0, 1]` signal to bipolar `[-1, 1]`.
    Bipolar,
}

impl Builtin {
    /// Pinned software math for portable, off-thread native note preparation.
    /// Uses workspace-pinned libm 0.2.16 with `force-soft-floats`. Extrema choose
    /// negative zero for min and positive zero for max, independently of order.
    /// Requires nearest-even arithmetic and gradual underflow.
    /// Existing evaluator entry points continue to use `eval` and Host math.
    #[must_use]
    pub fn eval_portable(self, args: &[f32]) -> f32 {
        let a = args.first().copied().unwrap_or(0.0);
        let b = args.get(1).copied().unwrap_or(0.0);
        match self {
            Self::Min => portable_min(a, b),
            Self::Max => portable_max(a, b),
            Self::Pow => libm::powf(a, b),
            Self::Sqrt => {
                if a < 0.0 {
                    0.0
                } else {
                    libm::sqrtf(a)
                }
            }
            Self::Exp => libm::expf(a),
            Self::Log => {
                if a <= 0.0 {
                    0.0
                } else {
                    libm::logf(a)
                }
            }
            Self::Sin => libm::sinf(a),
            Self::Cos => libm::cosf(a),
            Self::Tan => libm::tanf(a),
            Self::Atan => libm::atanf(a),
            Self::Atan2 => libm::atan2f(a, b),
            Self::Tanh => libm::tanhf(a),
            Self::Sigmoid => 1.0 / (1.0 + libm::expf(-a)),
            Self::Gauss => libm::expf(-a * a),
            Self::Semis => libm::exp2f(a / 12.0),
            Self::Mtof => 440.0 * libm::exp2f((a - 69.0) / 12.0),
            Self::Abs
            | Self::Sign
            | Self::Clamp
            | Self::Floor
            | Self::Ceil
            | Self::Round
            | Self::Trunc
            | Self::Quantize
            | Self::Lerp
            | Self::Smoothstep
            | Self::Unipolar
            | Self::Bipolar => self.eval(args),
        }
    }
    /// Number of operands this function consumes from the stack.
    #[must_use]
    pub fn arity(self) -> usize {
        match self {
            Self::Abs
            | Self::Sign
            | Self::Floor
            | Self::Ceil
            | Self::Round
            | Self::Trunc
            | Self::Sqrt
            | Self::Exp
            | Self::Log
            | Self::Sin
            | Self::Cos
            | Self::Tan
            | Self::Atan
            | Self::Tanh
            | Self::Sigmoid
            | Self::Gauss
            | Self::Semis
            | Self::Mtof
            | Self::Unipolar
            | Self::Bipolar => 1,
            Self::Min | Self::Max | Self::Quantize | Self::Pow | Self::Atan2 => 2,
            Self::Clamp | Self::Lerp | Self::Smoothstep => 3,
        }
    }

    /// Apply this function to its arguments (`args[0]` is the first argument).
    /// Pure scalar math, shared by the runtime evaluator and the compiler's
    /// constant folder so the two can never drift apart. Missing args read 0.
    #[must_use]
    pub fn eval(self, args: &[f32]) -> f32 {
        let a = args.first().copied().unwrap_or(0.0);
        let b = args.get(1).copied().unwrap_or(0.0);
        let c = args.get(2).copied().unwrap_or(0.0);
        match self {
            Self::Abs => a.abs(),
            Self::Sign => {
                if a > 0.0 {
                    1.0
                } else if a < 0.0 {
                    -1.0
                } else {
                    0.0
                }
            }
            Self::Min => a.min(b),
            Self::Max => a.max(b),
            Self::Clamp => safe_clamp(a, b, c),
            Self::Floor => a.floor(),
            Self::Ceil => a.ceil(),
            Self::Round => a.round(),
            Self::Trunc => a.trunc(),
            Self::Quantize => {
                if b == 0.0 {
                    a
                } else {
                    (a / b).round() * b
                }
            }
            Self::Pow => a.powf(b),
            Self::Sqrt => {
                if a < 0.0 {
                    0.0
                } else {
                    a.sqrt()
                }
            }
            Self::Exp => a.exp(),
            Self::Log => {
                if a <= 0.0 {
                    0.0
                } else {
                    a.ln()
                }
            }
            Self::Sin => a.sin(),
            Self::Cos => a.cos(),
            Self::Tan => a.tan(),
            Self::Atan => a.atan(),
            Self::Atan2 => a.atan2(b),
            Self::Tanh => a.tanh(),
            Self::Lerp => a + (b - a) * c,
            Self::Smoothstep => {
                let t = safe_div(c - a, b - a).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            }
            Self::Sigmoid => 1.0 / (1.0 + (-a).exp()),
            Self::Gauss => (-a * a).exp(),
            Self::Semis => (a / 12.0).exp2(),
            Self::Mtof => 440.0 * ((a - 69.0) / 12.0).exp2(),
            Self::Unipolar => a * 0.5 + 0.5,
            Self::Bipolar => a * 2.0 - 1.0,
        }
    }
}

// Portable extrema ignore one NaN, canonicalize two NaNs, and resolve equal
// signed zeros explicitly. Host `f32::min/max` may choose either zero operand.
pub(crate) fn portable_min(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        return if b.is_nan() { f32::NAN } else { b };
    }
    if b.is_nan() || a < b {
        a
    } else if a == b && a == 0.0 {
        f32::from_bits(a.to_bits() | b.to_bits())
    } else {
        b
    }
}

pub(crate) fn portable_max(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        return if b.is_nan() { f32::NAN } else { b };
    }
    if b.is_nan() || a > b {
        a
    } else if a == b && a == 0.0 {
        f32::from_bits(a.to_bits() & b.to_bits())
    } else {
        b
    }
}

// ---- shared NaN-safe math (used by the evaluator and the const folder) -----

/// Replace NaN/Inf with 0 — the layer-2 state sanitizer (decision: NaN poisoning
/// is fatal to persistent state).
#[must_use]
pub fn finite_or_zero(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

/// Division with `a / 0 → 0` (layer-1: NaN-free arithmetic at the source).
#[must_use]
pub fn safe_div(a: f32, b: f32) -> f32 {
    if b == 0.0 { 0.0 } else { a / b }
}

/// NaN-safe clamp: NaN value → 0; NaN bounds → ±∞; reversed bounds tolerated.
/// (`f32::clamp` panics on NaN bounds or `min > max`, so it cannot be used.)
#[must_use]
pub fn safe_clamp(v: f32, lo: f32, hi: f32) -> f32 {
    if v.is_nan() {
        return 0.0;
    }
    let lo = if lo.is_nan() { f32::NEG_INFINITY } else { lo };
    let hi = if hi.is_nan() { f32::INFINITY } else { hi };
    let (lo, hi) = if lo <= hi { (lo, hi) } else { (hi, lo) };
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// One bytecode instruction. Operand-stack conventions are noted per variant;
/// "pop b, pop a" means `b` was on top (pushed last).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// Push `constants[idx]`.
    PushConst(u16),
    /// Index a const lookup table baked into the constant pool. Pop the index
    /// `i`, push `constants[base + clamp(floor(i), 0, len-1)]`. The bounds clamp
    /// makes an out-of-range index safe (no panic); wrap with `% len` for
    /// sequencer semantics. `len` is always ≥ 1 (empty tables are rejected at
    /// compile time).
    IndexConst {
        base: u16,
        len: u16,
    },
    /// Push the voice-provided source value `sources[idx]`.
    PushSource(u16),
    /// Push the transient local slot `locals[idx]`.
    LoadLocal(u16),
    /// Pop and store into the transient local slot `locals[idx]`.
    StoreLocal(u16),

    // Arithmetic — pop b, pop a, push (a op b).
    Add,
    Sub,
    Mul,
    /// Safe division: `a / 0 → 0`.
    Div,
    /// Safe remainder: `a % 0 → 0`.
    Rem,
    Pow,

    // Unary — pop a, push.
    Neg,
    Not,

    // Comparison / logic — pop b, pop a, push 1.0 / 0.0.
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    Or,

    /// Ternary mux — pop els, pop then, pop cond; push `cond != 0 ? then : els`.
    /// Both arms are already evaluated (eager; decision: no short-circuit).
    Select,

    /// Apply a stateless built-in (pops `arity`, pushes one).
    Call(Builtin),

    // ---- stateful (the u16 is the base state-cell index) -----------------
    /// Compute one-pole smoothing alpha from dynamic time and rate.
    /// Pop rate, pop time; push `1.0` for `t <= 0` or `rate <= 0` (follow
    /// immediately, matching constant-time `lag`), `0.0` for NaN, else
    /// `clamp(1 - exp(-1 / (t * rate)), 0, 1)`. Stateless.
    LagAlpha,
    /// One-pole smoothing. Pop alpha, pop x. Coefficient `alpha` is supplied on
    /// the stack (precomputed constant, or computed from a dynamic time).
    Lag(u16),
    /// Slew limiter. Pop down, pop up, pop x (up/down in units per second).
    Slew(u16),
    /// Sample-and-hold on the rising edge of trig. Pop trig, pop x. Cells i, i+1.
    Sah(u16),
    /// Integrator. Pop x; state += x.
    Accum(u16),
    /// Resettable integrator. Pop reset, pop x; zero the sum on a rising edge of
    /// `reset`, else add `x`. Cells i (sum), i+1 (prev reset).
    AccumReset(u16),
    /// Change since the previous block. Pop x.
    Delta(u16),
    /// Own ramp `0→1` at the given rate (Hz). Pop rate.
    Phasor(u16),
    /// Phase-synced ramp. Pop sync, pop rate; reset phase to 0 on a rising edge
    /// of `sync`, else advance at `rate` Hz. Cells i (phase), i+1 (prev sync).
    PhasorSync(u16),
    /// Rising-edge detector → 1.0 on a rising edge, else 0.0. Pop x.
    Edge(u16),
    /// Count rising edges of trig. Pop trig. Cells i, i+1.
    Counter(u16),
    /// Seeded uniform random in `[lo, hi)`. Pop hi, pop lo. Uses the per-voice PRNG.
    Rand,
    /// Smooth random LFO — interpolated value noise. Pop rate (Hz); latch a new
    /// per-voice random target each `1/rate` seconds and smoothstep toward it.
    /// Cells i (phase 0..1), i+1 (segment start), i+2 (segment target).
    RandSmooth(u16),

    // ---- array-taking ops (the array lives in the constant pool) -----------
    /// Linear-interpolated table lookup. Pop `pos`; return the lerp between
    /// `pool[base + floor(pos)]` and its next neighbour by `fract(pos)`, with
    /// `pos` clamped to `0..len-1`. `len` is always ≥ 1.
    TableLin {
        base: u16,
        len: u16,
    },
    /// Snap a value (in semitones) to the nearest member of a scale table baked
    /// at `pool[base..base+len]`, octave-aware (each member is tested at ±12 so a
    /// pitch class near the octave boundary snaps across it). Pop the value.
    ScaleSnap {
        base: u16,
        len: u16,
    },

    // ---- audio-rate state + output (Phase 4 — audio-rate `eval_block`) -------
    /// Push the value of a user-declared persistent state cell (`state s`). Read a
    /// bare `s` → `LoadState(i)`. Unlike the stateful ops above (which own their
    /// cells implicitly), these cells are author-addressable difference-equation
    /// memory for custom IIR/feedback; the compiler routes their allocation through
    /// the same `alloc_state` cap as `lag`/`phasor`.
    LoadState(u16),
    /// Pop a value and store it into a user-declared state cell (`s = expr` →
    /// `StoreState(i)`). NaN/Inf is sanitized to 0 (layer-2), so a poisoned
    /// feedback value can never persist across samples.
    StoreState(u16),
    /// Pop a value and write it to output slot `slot`, sanitizing NaN/Inf to 0.
    /// A generic multi-out store whose slot meaning is set by the dialect: the
    /// audio grammar uses `0 = left`, `1 = right` (`out.left`/`out.right`); the
    /// `note_event` grammar uses `0 = pitch`, `1 = vel`, `2 = dur`, `3 = gate`
    /// (`out.pitch`/…); the control-ports grammar (the `Script` module) uses
    /// `0..3 = out1..out4`. A bare mono `out = expr` emits no store and leaves its
    /// value on the value stack instead (the `eval_block` fallback duplicates it
    /// to both audio channels; the `eval_multi` fallback maps it to slot 0). An
    /// unwritten slot stays `None` (pass-through / silent port).
    StoreOut(u8),
}

impl Op {
    /// Operand-stack effect `(pops, pushes)` of this instruction.
    #[must_use]
    pub fn stack_effect(self) -> (usize, usize) {
        match self {
            Self::PushConst(_) | Self::PushSource(_) | Self::LoadLocal(_) | Self::LoadState(_) => {
                (0, 1)
            }
            Self::StoreLocal(_) | Self::StoreState(_) | Self::StoreOut(_) => (1, 0),
            Self::Call(function) => (function.arity(), 1),
            Self::Select | Self::Slew(_) => (3, 1),
            Self::Add
            | Self::Sub
            | Self::Mul
            | Self::Div
            | Self::Rem
            | Self::Pow
            | Self::Eq
            | Self::Ne
            | Self::Lt
            | Self::Gt
            | Self::Le
            | Self::Ge
            | Self::And
            | Self::Or
            | Self::LagAlpha
            | Self::Lag(_)
            | Self::Sah(_)
            | Self::AccumReset(_)
            | Self::PhasorSync(_)
            | Self::Rand => (2, 1),
            Self::IndexConst { .. }
            | Self::Neg
            | Self::Not
            | Self::Accum(_)
            | Self::Delta(_)
            | Self::Phasor(_)
            | Self::Edge(_)
            | Self::Counter(_)
            | Self::RandSmooth(_)
            | Self::TableLin { .. }
            | Self::ScaleSnap { .. } => (1, 1),
        }
    }
}

/// Verified stack usage summary for one bytecode sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct StackUsage {
    pub max_depth: usize,
    pub final_depth: usize,
}

/// Bytecode evaluation-stack verification error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StackVerifyError {
    #[error("bytecode underflows evaluation stack at instruction {pc}")]
    Underflow { pc: usize },
    #[error("script exceeds evaluation stack depth ({depth} > {limit})")]
    Overflow { depth: usize, limit: usize },
    #[error("bytecode ends with evaluation stack depth {actual} (expected {expected})")]
    FinalDepth { actual: usize, expected: usize },
}

/// Verify evaluation-stack safety (no underflow, peak depth `<= MAX_STACK`, and
/// optional exact terminal stack depth) over `code`.
pub fn verify_stack(
    code: &[Op],
    expected_final: Option<usize>,
) -> Result<StackUsage, StackVerifyError> {
    let mut depth = 0usize;
    let mut max_depth = 0usize;
    for (pc, op) in code.iter().enumerate() {
        let (pops, pushes) = op.stack_effect();
        if depth < pops {
            return Err(StackVerifyError::Underflow { pc });
        }
        depth = depth - pops + pushes;
        if depth > MAX_STACK {
            return Err(StackVerifyError::Overflow {
                depth,
                limit: MAX_STACK,
            });
        }
        max_depth = max_depth.max(depth);
    }
    if let Some(expected) = expected_final
        && depth != expected
    {
        return Err(StackVerifyError::FinalDepth {
            actual: depth,
            expected,
        });
    }
    Ok(StackUsage {
        max_depth,
        final_depth: depth,
    })
}

/// An immutable, compiled YAMS program. Shared across voices behind an `Arc`;
/// per-voice mutable state lives in a separate [`super::RegisterFile`].
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledScript {
    pub(crate) code: Vec<Op>,
    pub(crate) constants: Vec<f32>,
    pub(crate) source_count: u16,
    pub(crate) state_count: u16,
}

impl CompiledScript {
    /// Build a compiled script from already-validated parts (the `synth_script`
    /// compiler enforces the caps before calling this).
    #[must_use]
    pub fn new(code: Vec<Op>, constants: Vec<f32>, source_count: u16, state_count: u16) -> Self {
        Self {
            code,
            constants,
            source_count,
            state_count,
        }
    }

    #[must_use]
    pub fn code(&self) -> &[Op] {
        &self.code
    }

    #[must_use]
    pub fn constants(&self) -> &[f32] {
        &self.constants
    }

    /// Number of source registers the voice must fill before [`Self::eval`].
    #[must_use]
    pub fn source_count(&self) -> u16 {
        self.source_count
    }

    /// Number of per-voice state cells this script uses.
    #[must_use]
    pub fn state_count(&self) -> u16 {
        self.state_count
    }
}
