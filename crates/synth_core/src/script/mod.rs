//! YAMS (*Yet Another Modulation Script*) real-time runtime.
//!
//! This module holds the audio-thread half of the Control Script layer:
//! the bytecode instruction set, the immutable [`CompiledScript`], and the
//! allocation-free stack-machine evaluator. The non-RT toolchain that *builds*
//! a `CompiledScript` from source text (lexer, parser, compiler, formatter)
//! lives in the `synth_script` crate. Cold backing inspection has a separate
//! private module. See `docs/yams.md`.

pub mod bound;
pub mod bytecode;
pub mod eval;
pub mod host;
pub mod knobs;
mod storage;

pub use bound::{
    AudioInputChannel, BoundScript, NoteField, ScriptContext, ScriptInput, ScriptParamDecl,
};
pub use bytecode::{
    Builtin, CompiledScript, MAX_ARRAY_STORAGE, MAX_ARRAYS, MAX_INSTRUCTIONS, MAX_LOCALS,
    MAX_NESTING_DEPTH, MAX_SOURCE_LEN, MAX_SOURCES, MAX_STACK, MAX_STATE, Op, SCRIPT_MAX_PARAMS,
    StackUsage, StackVerifyError, finite_or_zero, safe_clamp, safe_div, verify_stack,
};
pub use eval::{
    AudioBindings, AudioBlockInputs, AudioBlockOutputs, EvalContext, NoteFrequencyRange,
    NoteOutputs, RegisterFile, ScriptRegister,
};
pub use host::{SCRIPT_HOST_SLOTS, SCRIPT_PRNG_SEED, ScriptHost};
pub use knobs::{ScriptParams, knob_descriptor};
