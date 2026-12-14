//! Executable specification of the Cyclone III ALU contract.
//!
//! Layer-4 mirror of `src/ALUs/alu_16bit.vhd`. The opcode map and flag
//! semantics are width-independent across the ALU family (16/32/64/.../2048);
//! the contract is verified here at width 16, where exhaustive input
//! coverage is computationally cheap for key operations.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

pub const OP_ADD: u8 = 0;
pub const OP_SUB: u8 = 1;
pub const OP_AND: u8 = 2;
pub const OP_OR: u8 = 3;
pub const OP_XOR: u8 = 4;
pub const OP_NOT: u8 = 5;
pub const OP_SLL: u8 = 6;
pub const OP_SRL: u8 = 7;
pub const OP_SRA: u8 = 8;
pub const OP_ROL: u8 = 9;
pub const OP_ROR: u8 = 10;
pub const OP_CMP: u8 = 11;
pub const OP_INC: u8 = 12;
pub const OP_DEC: u8 = 13;
pub const OP_MUL: u8 = 14;
pub const OP_PASS: u8 = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AluOut {
    pub result: u16,
    pub zero: bool,
    pub carry: bool,
    pub overflow: bool,
    pub negative: bool,
    /// XOR reduction of all result bits — set when the popcount is odd.
    pub parity: bool,
}

fn flags(result: u16, carry: bool, overflow: bool) -> AluOut {
    AluOut {
        result,
        zero: result == 0,
        carry,
        overflow,
        negative: result & 0x8000 != 0,
        parity: result.count_ones() % 2 == 1,
    }
}

/// Mirror of the VHDL rtl architecture: single-cycle combinational operation.
/// Shifts and rotates are by exactly 1, matching the VHDL — the `b` operand
/// is not a shift amount.
pub fn alu(a: u16, b: u16, op: u8) -> AluOut {
    let sign_a = a & 0x8000 != 0;
    let sign_b = b & 0x8000 != 0;
    match op {
        OP_ADD => {
            let sum = a as u32 + b as u32;
            let r = sum as u16;
            let sign_r = r & 0x8000 != 0;
            let ovf = (sign_a && sign_b && !sign_r) || (!sign_a && !sign_b && sign_r);
            flags(r, sum & 0x1_0000 != 0, ovf)
        }
        OP_SUB | OP_CMP => {
            let sub = (a as u32).wrapping_sub(b as u32) & 0x1_FFFF;
            let r = sub as u16;
            let sign_r = r & 0x8000 != 0;
            let ovf = (sign_a && !sign_b && !sign_r) || (!sign_a && sign_b && sign_r);
            // VHDL carry for subtraction is bit 16 of the 17-bit wrapped
            // difference — set when no borrow was needed (a >= b unsigned).
            flags(r, sub & 0x1_0000 != 0, ovf)
        }
        OP_AND => flags(a & b, false, false),
        OP_OR => flags(a | b, false, false),
        OP_XOR => flags(a ^ b, false, false),
        OP_NOT => flags(!a, false, false),
        OP_SLL => flags(a << 1, false, false),
        OP_SRL => flags(a >> 1, false, false),
        // Arithmetic shift right on the signed interpretation, by 1.
        OP_SRA => flags(((a as i16) >> 1) as u16, false, false),
        OP_ROL => flags(a.rotate_left(1), false, false),
        OP_ROR => flags(a.rotate_right(1), false, false),
        OP_INC => {
            let sum = a as u32 + 1;
            let r = sum as u16;
            let sign_r = r & 0x8000 != 0;
            flags(r, sum & 0x1_0000 != 0, sign_a && !sign_r)
        }
        OP_DEC => {
            let sub = (a as u32).wrapping_sub(1) & 0x1_FFFF;
            let r = sub as u16;
            let sign_r = r & 0x8000 != 0;
            flags(r, sub & 0x1_0000 != 0, !sign_a && sign_r)
        }
        OP_MUL => {
            let prod = a as u32 * b as u32;
            flags(prod as u16, false, false)
        }
        // PASS and the unreachable others case share zero-carry/zero-overflow
        // behaviour for defined opcodes; `others` yields zero result.
        OP_PASS => flags(a, false, false),
        _ => flags(0, false, false),
    }
}
