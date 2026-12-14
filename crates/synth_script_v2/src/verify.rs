//! Authoritative off-thread bytecode stack verifier for YAMS.
//!
//! Kept outside `bytecode.rs` so error-derive attributes stay out of the
//! real-time VM region scanned by `render_loop_purity`.

use crate::bytecode::{
    MAX_DELAYS, MAX_LOCALS, MAX_REGISTERS, MAX_STACK, MAX_STATE, Op, RegLayout, RegOp,
    ScriptAdmissionMeta,
};

impl Op {
    /// Operand-stack effect `(pops, pushes)` of this instruction.
    /// Single source of truth shared by the compiler verifier and Core V2 admission.
    #[must_use]
    pub fn stack_effect(self) -> (usize, usize) {
        match self {
            Self::PushConst(_) | Self::PushSource(_) | Self::LoadLocal(_) | Self::LoadState(_) => {
                (0, 1)
            }
            Self::StoreLocal(_) | Self::StoreState(_) | Self::StoreOut(_) | Self::DelayWrite(_) => {
                (1, 0)
            }
            Self::Call(function) => (function.arity(), 1),
            Self::Select | Self::Slew(_) => (3, 1),
            Self::Add
            | Self::Sub
            | Self::Mul
            | Self::Div
            | Self::Rem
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
            | Self::Rand
            | Self::Pulse(_)
            | Self::PulseNote => (2, 1),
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
            | Self::TableWrap { .. }
            | Self::ScaleSnap { .. }
            | Self::Z1(_)
            | Self::DcBlock(_)
            | Self::DcBlockFixed { .. }
            | Self::DelayRead(_) => (1, 1),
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

/// Register-VM lowering / verification error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RegVerifyError {
    #[error("stack verification failed before register lowering: {0}")]
    Stack(#[from] StackVerifyError),
    #[error("program exceeds register file capacity ({MAX_REGISTERS} registers)")]
    RegisterOverflow,
    #[error("register instruction {pc} reads uninitialized register r{reg}")]
    UninitializedRead { pc: usize, reg: u8 },
    #[error("register instruction {pc} writes protected input/constant register r{reg}")]
    ProtectedWrite { pc: usize, reg: u8 },
    #[error("register instruction {pc} has out-of-range index")]
    OutOfRangeIndex { pc: usize },
}

/// Lower verified stack-IR [`Op`]s to 3-address [`RegOp`]s without allocating
/// scratch heap memory, emitting each `RegOp` via `emit`.
///
/// Register layout:
/// - `0..source_count`: inputs
/// - `source_count..source_count + scalar_const_count`: pre-loaded scalar constants
///   from `constants[scalar_const_base..]`
/// - `source_count + scalar_const_count..reg_count`: SSA temporaries
pub(crate) fn lower_to_reg_into(
    ops: &[Op],
    constants: &[f32],
    layout_in: RegLayout,
    mut emit: impl FnMut(RegOp),
) -> Result<(RegLayout, ScriptAdmissionMeta), RegVerifyError> {
    let usage = verify_stack(ops, None)?;
    let source_count = layout_in.source_count;
    let state_count = layout_in.state_count;
    let delay_count = layout_in.delay_count;
    let scalar_const_base = layout_in.scalar_const_base;
    let src_count = usize::from(source_count);
    let temp_reserve = MAX_STACK + MAX_LOCALS;
    if src_count > MAX_REGISTERS {
        return Err(RegVerifyError::RegisterOverflow);
    }
    let max_const_regs = MAX_REGISTERS.saturating_sub(src_count.saturating_add(temp_reserve));
    let base_usize = if constants.len() <= max_const_regs {
        0
    } else {
        usize::from(scalar_const_base).min(constants.len())
    };
    let avail_consts = constants.len().saturating_sub(base_usize);
    let const_count = avail_consts.min(max_const_regs);
    let temp_base = src_count + const_count;
    let mut max_reg_used = temp_base;

    let mut stack = [0u8; MAX_STACK];
    let mut sp = 0usize;
    let mut local_map = [0u8; MAX_LOCALS];
    let mut local_init = [false; MAX_LOCALS];
    let mut max_local = 0usize;
    let mut vm_work = 0u64;

    let checked_cell = |cell: u16, pc: usize| -> Result<u8, RegVerifyError> {
        if usize::from(cell) >= MAX_STATE {
            Err(RegVerifyError::OutOfRangeIndex { pc })
        } else {
            Ok(cell as u8)
        }
    };

    let alloc_reg = |stack: &[u8; MAX_STACK],
                     sp: usize,
                     local_map: &[u8; MAX_LOCALS],
                     local_init: &[bool; MAX_LOCALS],
                     max_used: &mut usize|
     -> Result<u8, RegVerifyError> {
        let mut in_use = [false; MAX_REGISTERS];
        for &r in &stack[..sp] {
            in_use[usize::from(r)] = true;
        }
        for i in 0..MAX_LOCALS {
            if local_init[i] {
                in_use[usize::from(local_map[i])] = true;
            }
        }
        for (r, &used) in in_use.iter().enumerate().skip(temp_base) {
            if !used {
                if r + 1 > *max_used {
                    *max_used = r + 1;
                }
                return Ok(r as u8);
            }
        }
        Err(RegVerifyError::RegisterOverflow)
    };

    for (pc, &op) in ops.iter().enumerate() {
        let extra = match op {
            Op::ScaleSnap { len, .. } => 3 * u64::from(len),
            _ => 0,
        };
        vm_work = vm_work.saturating_add(1 + extra);

        match op {
            Op::PushSource(i) => {
                let idx = usize::from(i);
                if idx >= src_count {
                    return Err(RegVerifyError::OutOfRangeIndex { pc });
                }
                stack[sp] = idx as u8;
                sp += 1;
            }
            Op::PushConst(i) => {
                let idx = usize::from(i);
                if idx >= base_usize && idx - base_usize < const_count {
                    stack[sp] = (src_count + (idx - base_usize)) as u8;
                    sp += 1;
                } else {
                    let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                    emit(RegOp::LoadConst { dst, idx: i });
                    stack[sp] = dst;
                    sp += 1;
                }
            }
            Op::StoreLocal(i) => {
                let idx = usize::from(i);
                if idx >= MAX_LOCALS {
                    return Err(RegVerifyError::OutOfRangeIndex { pc });
                }
                max_local = max_local.max(idx + 1);
                sp -= 1;
                local_map[idx] = stack[sp];
                local_init[idx] = true;
            }
            Op::LoadLocal(i) => {
                let idx = usize::from(i);
                if idx >= MAX_LOCALS {
                    return Err(RegVerifyError::OutOfRangeIndex { pc });
                }
                max_local = max_local.max(idx + 1);
                if !local_init[idx] {
                    // Explicit zero load if an uninitialized local is read.
                    let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                    emit(RegOp::LoadZero { dst });
                    stack[sp] = dst;
                    sp += 1;
                } else {
                    stack[sp] = local_map[idx];
                    sp += 1;
                }
            }
            Op::LoadState(cell) => {
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::LoadState {
                    dst,
                    cell: checked_cell(cell, pc)?,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::StoreState(cell) => {
                sp -= 1;
                emit(RegOp::StoreState {
                    cell: checked_cell(cell, pc)?,
                    src: stack[sp],
                });
            }
            Op::StoreOut(slot) => {
                sp -= 1;
                emit(RegOp::StoreOut {
                    slot,
                    src: stack[sp],
                });
            }
            Op::DelayWrite(delay) => {
                sp -= 1;
                emit(RegOp::DelayWrite {
                    delay,
                    src: stack[sp],
                });
            }
            Op::Add => {
                let b = stack[sp - 1];
                let a = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Add { dst, a, b });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Sub => {
                let b = stack[sp - 1];
                let a = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Sub { dst, a, b });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Mul => {
                let b = stack[sp - 1];
                let a = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Mul { dst, a, b });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Div => {
                let b = stack[sp - 1];
                let a = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Div { dst, a, b });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Rem => {
                let b = stack[sp - 1];
                let a = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Rem { dst, a, b });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Eq => {
                let b = stack[sp - 1];
                let a = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Eq { dst, a, b });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Ne => {
                let b = stack[sp - 1];
                let a = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Ne { dst, a, b });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Lt => {
                let b = stack[sp - 1];
                let a = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Lt { dst, a, b });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Gt => {
                let b = stack[sp - 1];
                let a = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Gt { dst, a, b });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Le => {
                let b = stack[sp - 1];
                let a = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Le { dst, a, b });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Ge => {
                let b = stack[sp - 1];
                let a = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Ge { dst, a, b });
                stack[sp] = dst;
                sp += 1;
            }
            Op::And => {
                let b = stack[sp - 1];
                let a = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::And { dst, a, b });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Or => {
                let b = stack[sp - 1];
                let a = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Or { dst, a, b });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Neg => {
                sp -= 1;
                let a = stack[sp];
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Neg { dst, a });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Not => {
                sp -= 1;
                let a = stack[sp];
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Not { dst, a });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Select => {
                let els = stack[sp - 1];
                let then = stack[sp - 2];
                let cond = stack[sp - 3];
                sp -= 3;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Select {
                    dst,
                    cond,
                    then,
                    els,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Call(func) => match func.arity() {
                1 => {
                    sp -= 1;
                    let a = stack[sp];
                    let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                    emit(RegOp::Call1 { dst, func, a });
                    stack[sp] = dst;
                    sp += 1;
                }
                2 => {
                    let b = stack[sp - 1];
                    let a = stack[sp - 2];
                    sp -= 2;
                    let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                    emit(RegOp::Call2 { dst, func, a, b });
                    stack[sp] = dst;
                    sp += 1;
                }
                _ => {
                    let c = stack[sp - 1];
                    let b = stack[sp - 2];
                    let a = stack[sp - 3];
                    sp -= 3;
                    let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                    emit(RegOp::Call3 { dst, func, a, b, c });
                    stack[sp] = dst;
                    sp += 1;
                }
            },
            Op::LagAlpha => {
                let rate = stack[sp - 1];
                let t = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::LagAlpha { dst, t, rate });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Lag(cell) => {
                let alpha = stack[sp - 1];
                let x = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Lag {
                    dst,
                    cell: checked_cell(cell, pc)?,
                    x,
                    alpha,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Slew(cell) => {
                let down = stack[sp - 1];
                let up = stack[sp - 2];
                let x = stack[sp - 3];
                sp -= 3;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Slew {
                    dst,
                    cell: checked_cell(cell, pc)?,
                    x,
                    up,
                    down,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Sah(cell) => {
                let trig = stack[sp - 1];
                let x = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Sah {
                    dst,
                    cell: checked_cell(cell, pc)?,
                    x,
                    trig,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Accum(cell) => {
                sp -= 1;
                let x = stack[sp];
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Accum {
                    dst,
                    cell: checked_cell(cell, pc)?,
                    x,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::AccumReset(cell) => {
                let reset = stack[sp - 1];
                let x = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::AccumReset {
                    dst,
                    cell: checked_cell(cell, pc)?,
                    x,
                    reset,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Delta(cell) => {
                sp -= 1;
                let x = stack[sp];
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Delta {
                    dst,
                    cell: checked_cell(cell, pc)?,
                    x,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Phasor(cell) => {
                sp -= 1;
                let rate = stack[sp];
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Phasor {
                    dst,
                    cell: checked_cell(cell, pc)?,
                    rate,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::PhasorSync(cell) => {
                let sync = stack[sp - 1];
                let rate = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::PhasorSync {
                    dst,
                    cell: checked_cell(cell, pc)?,
                    rate,
                    sync,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Edge(cell) => {
                sp -= 1;
                let x = stack[sp];
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Edge {
                    dst,
                    cell: checked_cell(cell, pc)?,
                    x,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Counter(cell) => {
                sp -= 1;
                let trig = stack[sp];
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Counter {
                    dst,
                    cell: checked_cell(cell, pc)?,
                    trig,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Rand => {
                let hi = stack[sp - 1];
                let lo = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Rand { dst, lo, hi });
                stack[sp] = dst;
                sp += 1;
            }
            Op::RandSmooth(cell) => {
                sp -= 1;
                let rate = stack[sp];
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::RandSmooth {
                    dst,
                    cell: checked_cell(cell, pc)?,
                    rate,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Z1(cell) => {
                sp -= 1;
                let x = stack[sp];
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Z1 {
                    dst,
                    cell: checked_cell(cell, pc)?,
                    x,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::DcBlock(cell) => {
                sp -= 1;
                let x = stack[sp];
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::DcBlock {
                    dst,
                    cell: checked_cell(cell, pc)?,
                    x,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::DcBlockFixed { state, coeff_idx } => {
                let x = stack[sp - 1];
                let cidx = usize::from(coeff_idx);
                let coeff = if cidx >= base_usize && cidx - base_usize < const_count {
                    (src_count + (cidx - base_usize)) as u8
                } else {
                    let c = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                    emit(RegOp::LoadConst {
                        dst: c,
                        idx: coeff_idx,
                    });
                    c
                };
                sp -= 1;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::DcBlockFixed {
                    dst,
                    cell: checked_cell(state, pc)?,
                    x,
                    coeff,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::Pulse(cell) => {
                let div = stack[sp - 1];
                let beat = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::Pulse {
                    dst,
                    cell: checked_cell(cell, pc)?,
                    beat,
                    div,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::PulseNote => {
                let div = stack[sp - 1];
                let beat = stack[sp - 2];
                sp -= 2;
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::PulseNote { dst, beat, div });
                stack[sp] = dst;
                sp += 1;
            }
            Op::IndexConst { base, len } => {
                sp -= 1;
                let idx = stack[sp];
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::IndexConst {
                    dst,
                    idx,
                    base,
                    len,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::TableLin { base, len } => {
                sp -= 1;
                let pos = stack[sp];
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::TableLin {
                    dst,
                    pos,
                    base,
                    len,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::TableWrap { base, len } => {
                sp -= 1;
                let pos = stack[sp];
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::TableWrap {
                    dst,
                    pos,
                    base,
                    len,
                });
                stack[sp] = dst;
                sp += 1;
            }
            Op::ScaleSnap { base, len } => {
                sp -= 1;
                let x = stack[sp];
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::ScaleSnap { dst, x, base, len });
                stack[sp] = dst;
                sp += 1;
            }
            Op::DelayRead(delay) => {
                sp -= 1;
                let tap = stack[sp];
                let dst = alloc_reg(&stack, sp, &local_map, &local_init, &mut max_reg_used)?;
                emit(RegOp::DelayRead { dst, delay, tap });
                stack[sp] = dst;
                sp += 1;
            }
        }
    }

    let mono_reg = (sp > 0).then(|| stack[sp - 1]);
    let layout = RegLayout {
        source_count,
        state_count,
        delay_count,
        scalar_const_base: base_usize as u16,
        scalar_const_count: const_count as u8,
        mono_reg,
        reg_count: max_reg_used as u16,
    };
    let admission = ScriptAdmissionMeta {
        logical_instructions: u16::try_from(ops.len()).unwrap_or(u16::MAX),
        max_stack_depth: u8::try_from(usage.max_depth).unwrap_or(u8::MAX),
        logical_locals: u8::try_from(max_local).unwrap_or(u8::MAX),
        vm_work_units: vm_work,
    };
    Ok((layout, admission))
}

/// Convenience allocating wrapper over [`lower_to_reg_into`] + [`verify_reg_code`].
pub fn lower_to_reg(
    ops: &[Op],
    constants: &[f32],
    source_count: u16,
    state_count: u16,
    scalar_const_base: u16,
) -> Result<(Vec<RegOp>, RegLayout, ScriptAdmissionMeta), RegVerifyError> {
    let mut code = Vec::with_capacity(ops.len());
    let (layout, admission) = lower_to_reg_into(
        ops,
        constants,
        RegLayout {
            source_count,
            state_count,
            scalar_const_base,
            ..RegLayout::default()
        },
        |op| code.push(op),
    )?;
    verify_reg_code(&code, layout, constants.len())?;
    Ok((code, layout, admission))
}

/// Verify definite assignment, protected input/constant ranges, and state/delay/slot
/// bounds on lowered [`RegOp`] bytecode (zero heap allocations).
pub fn verify_reg_code(
    code: &[RegOp],
    layout: RegLayout,
    constants_len: usize,
) -> Result<(), RegVerifyError> {
    let protected_end =
        usize::from(layout.source_count).saturating_add(usize::from(layout.scalar_const_count));
    if protected_end > MAX_REGISTERS || usize::from(layout.reg_count) > MAX_REGISTERS {
        return Err(RegVerifyError::RegisterOverflow);
    }
    let state_limit = usize::from(layout.state_count);
    if state_limit > MAX_STATE {
        return Err(RegVerifyError::OutOfRangeIndex { pc: 0 });
    }
    let delay_limit = usize::from(layout.delay_count);
    if delay_limit > MAX_DELAYS {
        return Err(RegVerifyError::OutOfRangeIndex { pc: 0 });
    }
    let const_window_end = usize::from(layout.scalar_const_base)
        .saturating_add(usize::from(layout.scalar_const_count));
    if const_window_end > constants_len {
        return Err(RegVerifyError::OutOfRangeIndex { pc: 0 });
    }
    let mut init = [false; MAX_REGISTERS];
    for slot in init.iter_mut().take(protected_end) {
        *slot = true;
    }

    let check_read =
        |init: &[bool; MAX_REGISTERS], pc: usize, reg: u8| -> Result<(), RegVerifyError> {
            if !init[usize::from(reg)] {
                return Err(RegVerifyError::UninitializedRead { pc, reg });
            }
            Ok(())
        };
    let check_write =
        |init: &mut [bool; MAX_REGISTERS], pc: usize, dst: u8| -> Result<(), RegVerifyError> {
            let idx = usize::from(dst);
            if idx < protected_end {
                return Err(RegVerifyError::ProtectedWrite { pc, reg: dst });
            }
            init[idx] = true;
            Ok(())
        };
    let check_state = |pc: usize, cell: u8, width: usize| -> Result<(), RegVerifyError> {
        let end = usize::from(cell).saturating_add(width);
        if end > state_limit {
            return Err(RegVerifyError::OutOfRangeIndex { pc });
        }
        Ok(())
    };

    for (pc, &op) in code.iter().enumerate() {
        match op {
            RegOp::LoadConst { dst, idx } => {
                if usize::from(idx) >= constants_len {
                    return Err(RegVerifyError::OutOfRangeIndex { pc });
                }
                check_write(&mut init, pc, dst)?;
            }
            RegOp::LoadZero { dst } => {
                check_write(&mut init, pc, dst)?;
            }
            RegOp::Add { dst, a, b }
            | RegOp::Sub { dst, a, b }
            | RegOp::Mul { dst, a, b }
            | RegOp::Div { dst, a, b }
            | RegOp::Rem { dst, a, b }
            | RegOp::Eq { dst, a, b }
            | RegOp::Ne { dst, a, b }
            | RegOp::Lt { dst, a, b }
            | RegOp::Gt { dst, a, b }
            | RegOp::Le { dst, a, b }
            | RegOp::Ge { dst, a, b }
            | RegOp::And { dst, a, b }
            | RegOp::Or { dst, a, b }
            | RegOp::LagAlpha { dst, t: a, rate: b }
            | RegOp::Rand { dst, lo: a, hi: b }
            | RegOp::PulseNote {
                dst,
                beat: a,
                div: b,
            }
            | RegOp::Call2 { dst, a, b, .. } => {
                check_read(&init, pc, a)?;
                check_read(&init, pc, b)?;
                check_write(&mut init, pc, dst)?;
            }
            RegOp::Neg { dst, a } | RegOp::Not { dst, a } | RegOp::Call1 { dst, a, .. } => {
                check_read(&init, pc, a)?;
                check_write(&mut init, pc, dst)?;
            }
            RegOp::Select {
                dst,
                cond: a,
                then: b,
                els: c,
            }
            | RegOp::Call3 { dst, a, b, c, .. } => {
                check_read(&init, pc, a)?;
                check_read(&init, pc, b)?;
                check_read(&init, pc, c)?;
                check_write(&mut init, pc, dst)?;
            }
            RegOp::LoadState { dst, cell } => {
                check_state(pc, cell, 1)?;
                check_write(&mut init, pc, dst)?;
            }
            RegOp::StoreState { cell, src } => {
                check_state(pc, cell, 1)?;
                check_read(&init, pc, src)?;
            }
            RegOp::StoreOut { slot, src } => {
                if slot >= 4 {
                    return Err(RegVerifyError::OutOfRangeIndex { pc });
                }
                check_read(&init, pc, src)?;
            }
            RegOp::Lag {
                dst,
                cell,
                x,
                alpha,
            }
            | RegOp::Pulse {
                dst,
                cell,
                beat: x,
                div: alpha,
            } => {
                check_state(pc, cell, 1)?;
                check_read(&init, pc, x)?;
                check_read(&init, pc, alpha)?;
                check_write(&mut init, pc, dst)?;
            }
            RegOp::Sah {
                dst,
                cell,
                x,
                trig: alpha,
            }
            | RegOp::AccumReset {
                dst,
                cell,
                x,
                reset: alpha,
            }
            | RegOp::PhasorSync {
                dst,
                cell,
                rate: x,
                sync: alpha,
            } => {
                check_state(pc, cell, 2)?;
                check_read(&init, pc, x)?;
                check_read(&init, pc, alpha)?;
                check_write(&mut init, pc, dst)?;
            }
            RegOp::Slew {
                dst,
                cell,
                x,
                up,
                down,
            } => {
                check_state(pc, cell, 1)?;
                check_read(&init, pc, x)?;
                check_read(&init, pc, up)?;
                check_read(&init, pc, down)?;
                check_write(&mut init, pc, dst)?;
            }
            RegOp::Accum { dst, cell, x }
            | RegOp::Delta { dst, cell, x }
            | RegOp::Phasor { dst, cell, rate: x }
            | RegOp::Edge { dst, cell, x }
            | RegOp::Z1 { dst, cell, x } => {
                check_state(pc, cell, 1)?;
                check_read(&init, pc, x)?;
                check_write(&mut init, pc, dst)?;
            }
            RegOp::Counter { dst, cell, trig: x } | RegOp::DcBlock { dst, cell, x } => {
                check_state(pc, cell, 2)?;
                check_read(&init, pc, x)?;
                check_write(&mut init, pc, dst)?;
            }
            RegOp::RandSmooth { dst, cell, rate: x } => {
                check_state(pc, cell, 3)?;
                check_read(&init, pc, x)?;
                check_write(&mut init, pc, dst)?;
            }
            RegOp::DcBlockFixed {
                dst,
                cell,
                x,
                coeff,
            } => {
                check_state(pc, cell, 2)?;
                check_read(&init, pc, x)?;
                check_read(&init, pc, coeff)?;
                check_write(&mut init, pc, dst)?;
            }
            RegOp::IndexConst {
                dst,
                idx: a,
                base,
                len,
            }
            | RegOp::TableLin {
                dst,
                pos: a,
                base,
                len,
            }
            | RegOp::TableWrap {
                dst,
                pos: a,
                base,
                len,
            }
            | RegOp::ScaleSnap {
                dst,
                x: a,
                base,
                len,
            } => {
                let end = usize::from(base).saturating_add(usize::from(len));
                if len == 0 || end > constants_len {
                    return Err(RegVerifyError::OutOfRangeIndex { pc });
                }
                check_read(&init, pc, a)?;
                check_write(&mut init, pc, dst)?;
            }
            RegOp::DelayRead { dst, delay, tap } => {
                if usize::from(delay) >= delay_limit {
                    return Err(RegVerifyError::OutOfRangeIndex { pc });
                }
                check_read(&init, pc, tap)?;
                check_write(&mut init, pc, dst)?;
            }
            RegOp::DelayWrite { delay, src } => {
                if usize::from(delay) >= delay_limit {
                    return Err(RegVerifyError::OutOfRangeIndex { pc });
                }
                check_read(&init, pc, src)?;
            }
        }
    }
    if let Some(mono) = layout.mono_reg
        && !init[usize::from(mono)]
    {
        return Err(RegVerifyError::UninitializedRead {
            pc: code.len(),
            reg: mono,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytecode::Builtin;

    #[test]
    fn verify_reg_code_rejects_uninit_read_protected_write_and_oob_indices() {
        let layout = RegLayout {
            source_count: 2,
            state_count: 1,
            delay_count: 0,
            scalar_const_base: 0,
            scalar_const_count: 1,
            mono_reg: Some(3),
            reg_count: 4,
        };
        // Reading unassigned register r4 must fail.
        assert_eq!(
            verify_reg_code(&[RegOp::Add { dst: 3, a: 0, b: 4 }], layout, 1),
            Err(RegVerifyError::UninitializedRead { pc: 0, reg: 4 })
        );
        // Writing protected input register r0 or constant register r2 must fail.
        assert_eq!(
            verify_reg_code(&[RegOp::Add { dst: 0, a: 0, b: 1 }], layout, 1),
            Err(RegVerifyError::ProtectedWrite { pc: 0, reg: 0 })
        );
        assert_eq!(
            verify_reg_code(&[RegOp::Add { dst: 2, a: 0, b: 1 }], layout, 1),
            Err(RegVerifyError::ProtectedWrite { pc: 0, reg: 2 })
        );
        // Out-of-range output slot, state cell, delay line, and table range fail.
        assert_eq!(
            verify_reg_code(&[RegOp::StoreOut { slot: 4, src: 0 }], layout, 1),
            Err(RegVerifyError::OutOfRangeIndex { pc: 0 })
        );
        assert_eq!(
            verify_reg_code(
                &[RegOp::LoadState {
                    dst: 3,
                    cell: MAX_STATE as u8,
                }],
                layout,
                1
            ),
            Err(RegVerifyError::OutOfRangeIndex { pc: 0 })
        );
        assert_eq!(
            verify_reg_code(
                &[RegOp::DelayRead {
                    dst: 3,
                    delay: MAX_DELAYS as u8,
                    tap: 0,
                }],
                layout,
                1
            ),
            Err(RegVerifyError::OutOfRangeIndex { pc: 0 })
        );
        assert_eq!(
            verify_reg_code(
                &[RegOp::TableWrap {
                    dst: 3,
                    pos: 0,
                    base: 0,
                    len: 2,
                }],
                layout,
                1
            ),
            Err(RegVerifyError::OutOfRangeIndex { pc: 0 })
        );
        // Valid 3-address op passes.
        assert_eq!(
            verify_reg_code(&[RegOp::Add { dst: 3, a: 0, b: 2 }], layout, 1),
            Ok(())
        );
        // Full multi-cell state footprint and state_count bounds are enforced.
        let max_state_layout = RegLayout {
            source_count: 1,
            state_count: MAX_STATE as u16,
            delay_count: 0,
            scalar_const_base: 0,
            scalar_const_count: 1,
            mono_reg: Some(2),
            reg_count: 3,
        };
        assert_eq!(
            verify_reg_code(
                &[RegOp::RandSmooth {
                    dst: 2,
                    cell: 15,
                    rate: 0,
                }],
                max_state_layout,
                1
            ),
            Err(RegVerifyError::OutOfRangeIndex { pc: 0 })
        );
        assert_eq!(
            verify_reg_code(
                &[RegOp::DcBlock {
                    dst: 2,
                    cell: 15,
                    x: 0,
                }],
                max_state_layout,
                1
            ),
            Err(RegVerifyError::OutOfRangeIndex { pc: 0 })
        );
        assert_eq!(
            verify_reg_code(
                &[RegOp::LoadState { dst: 3, cell: 1 }],
                layout, // state_count == 1
                1
            ),
            Err(RegVerifyError::OutOfRangeIndex { pc: 0 })
        );
        // Invalid LoadConst index and out-of-range scalar constant window fail.
        assert_eq!(
            verify_reg_code(&[RegOp::LoadConst { dst: 3, idx: 1 }], layout, 1),
            Err(RegVerifyError::OutOfRangeIndex { pc: 0 })
        );
        assert_eq!(
            verify_reg_code(&[], layout, 0),
            Err(RegVerifyError::OutOfRangeIndex { pc: 0 })
        );
    }

    #[test]
    fn dead_temp_recycling_handles_max_length_chain_and_large_constant_tables() {
        // 255 chained unary ops on 1 source: must recycle a single temp register!
        let mut ops = Vec::with_capacity(256);
        ops.push(Op::PushSource(0));
        for _ in 0..255 {
            ops.push(Op::Call(Builtin::Abs));
        }
        let (code, layout, admission) = lower_to_reg(&ops, &[], 1, 0, 0).unwrap();
        assert_eq!(code.len(), 255);
        assert_eq!(admission.logical_instructions, 256);
        assert_eq!(layout.reg_count, 2); // r0 = source, r1 = single recycled temp!

        // 512-element table + scalar constant after it: skips array window into LoadConst or scalar window.
        let mut constants = vec![0.25_f32; 512];
        constants.push(3.5);
        let ops = vec![
            Op::PushSource(0),
            Op::TableWrap { base: 0, len: 512 },
            Op::PushConst(512),
            Op::Add,
        ];
        let (code, layout, _) = lower_to_reg(&ops, &constants, 1, 0, 512).unwrap();
        assert_eq!(layout.scalar_const_base, 512);
        assert_eq!(layout.scalar_const_count, 1);
        assert_eq!(code.len(), 2); // TableWrap + Add (zero PushConst/LoadConst!)
    }
}
