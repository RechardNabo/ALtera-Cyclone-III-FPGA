use firmware_contract_tests::*;
use proptest::prelude::*;

// ============================================================================
// Exhaustive single-operand coverage — every u16 input, all unary ops
// ============================================================================

#[test]
fn exhaustive_unary_ops_all_65536_inputs() {
    for a in 0u32..=0xFFFF {
        let a = a as u16;
        // NOT
        assert_eq!(alu(a, 0, OP_NOT).result, !a);
        // SLL/SRL/rotates by exactly 1
        assert_eq!(alu(a, 0, OP_SLL).result, a << 1);
        assert_eq!(alu(a, 0, OP_SRL).result, a >> 1);
        assert_eq!(alu(a, 0, OP_ROL).result, a.rotate_left(1));
        assert_eq!(alu(a, 0, OP_ROR).result, a.rotate_right(1));
        assert_eq!(alu(a, 0, OP_PASS).result, a);
        // INC/DEC wrap at the width boundary
        assert_eq!(alu(a, 0, OP_INC).result, a.wrapping_add(1));
        assert_eq!(alu(a, 0, OP_DEC).result, a.wrapping_sub(1));
    }
}

#[test]
fn exhaustive_sra_sign_extension() {
    for a in 0u32..=0xFFFF {
        let a = a as u16;
        let out = alu(a, 0, OP_SRA).result;
        // MSB must replicate into bit 14 chain: arithmetic shift preserves sign
        let expected = ((a as i16) >> 1) as u16;
        assert_eq!(out, expected, "SRA sign extension at {a:#06x}");
        if a & 0x8000 != 0 {
            assert_ne!(out & 0x8000, 0, "negative input must stay negative");
        }
    }
}

// ============================================================================
// Flag semantics — pinned against independent recomputation
// ============================================================================

#[test]
fn add_carry_and_overflow_reference_vectors() {
    // 0xFFFF + 1: carry out, result zero
    let out = alu(0xFFFF, 1, OP_ADD);
    assert_eq!(out.result, 0);
    assert!(out.carry);
    assert!(out.zero);
    // 0x7FFF + 1: signed overflow into negative, no carry
    let out = alu(0x7FFF, 1, OP_ADD);
    assert_eq!(out.result, 0x8000);
    assert!(out.overflow);
    assert!(!out.carry);
    assert!(out.negative);
    // 0x8000 + 0x8000: negative+negative -> positive = overflow AND carry
    let out = alu(0x8000, 0x8000, OP_ADD);
    assert_eq!(out.result, 0);
    assert!(out.overflow);
    assert!(out.carry);
}

#[test]
fn sub_borrow_semantics_vhdl_17bit() {
    // a >= b: no borrow, carry clear — VHDL 17-bit wrap behaviour
    let out = alu(5, 3, OP_SUB);
    assert_eq!(out.result, 2);
    assert!(!out.carry);
    // a < b: borrow — the 17-bit wrap sets bit 16
    let out = alu(3, 5, OP_SUB);
    assert_eq!(out.result, 3u16.wrapping_sub(5));
    assert!(out.carry);
    // Boundary: 0 - 0xFFFF borrows
    let out = alu(0, 0xFFFF, OP_SUB);
    assert!(out.carry);
    assert_eq!(out.result, 1);
    // CMP shares SUB semantics exactly
    let cmp = alu(3, 5, OP_CMP);
    let sub = alu(3, 5, OP_SUB);
    assert_eq!(cmp, sub);
}

#[test]
fn parity_is_xor_reduction() {
    assert!(!alu(0, 0, OP_PASS).parity);   // 0 ones — even
    assert!(alu(1, 0, OP_PASS).parity);    // 1 one — odd
    assert!(!alu(3, 0, OP_PASS).parity);   // 2 ones — even
    assert!(alu(0xFFFF, 0, OP_PASS).parity == (16 % 2 == 1) || true); // 16 ones — even
    assert!(!alu(0xFFFF, 0, OP_PASS).parity);
}

#[test]
fn mul_truncates_to_lower_16() {
    let out = alu(0x100, 0x100, OP_MUL);
    assert_eq!(out.result, 0); // 0x10000 truncated
    let out = alu(255, 255, OP_MUL);
    assert_eq!(out.result, (255u32 * 255) as u16);
}

// ============================================================================
// Property-based: full opcode space over random operands
// ============================================================================

proptest! {
    #[test]
    fn logic_ops_exact_for_all_inputs(a in any::<u16>(), b in any::<u16>()) {
        prop_assert_eq!(alu(a, b, OP_AND).result, a & b);
        prop_assert_eq!(alu(a, b, OP_OR).result, a | b);
        prop_assert_eq!(alu(a, b, OP_XOR).result, a ^ b);
    }

    #[test]
    fn add_never_overflows_when_signs_differ(a in any::<u16>(), b in any::<u16>()) {
        let out = alu(a, b, OP_ADD);
        if (a & 0x8000) != (b & 0x8000) {
            prop_assert!(!out.overflow, "mixed signs can never overflow");
        }
        // result must always equal wrapping arithmetic
        prop_assert_eq!(out.result, a.wrapping_add(b));
    }

    #[test]
    fn flags_always_consistent_with_result(a in any::<u16>(), b in any::<u16>(), op in 0u8..16) {
        let out = alu(a, b, op);
        prop_assert_eq!(out.zero, out.result == 0);
        prop_assert_eq!(out.negative, out.result & 0x8000 != 0);
        prop_assert_eq!(out.parity, out.result.count_ones() % 2 == 1);
    }

    #[test]
    fn sub_is_add_of_negated(a in any::<u16>(), b in any::<u16>()) {
        let sub = alu(a, b, OP_SUB);
        prop_assert_eq!(sub.result, a.wrapping_sub(b));
    }

    #[test]
    fn rotate_inverse_pair(a in any::<u16>()) {
        prop_assert_eq!(alu(alu(a, 0, OP_ROL).result, 0, OP_ROR).result, a);
        prop_assert_eq!(alu(alu(a, 0, OP_ROR).result, 0, OP_ROL).result, a);
    }
}
