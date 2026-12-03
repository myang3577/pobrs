//! Regression tests for the `PoE` 2 formula and parity fixes of each review wave.

mod common;

mod wave_fixes {
    mod p1_fixes;
    mod p61_fixes;
    mod phase4 {
        mod p53_fixes;
        mod p56_fixes;
        mod p59_fixes;
        mod p68_reservation_fixes;
        mod p73_wave15_fixes;
        mod p76_fixes;
        mod p79_fixes;
        mod p82_wave18_fixes;
        mod p84_wave21_22_fixes;
        mod p85_wave25_fixes;
        mod p98_wave26_fixes;
        mod skill_base_mods;
    }
    mod wave10_fixes;
    mod wave12_fixes;
    mod wave3_fixes;
    mod wave4_fixes;
    mod wave4_p1_fixes;
    mod wave5_fixes;
    mod wave6_fixes;
    mod wave7_ehp_cost_fixes;
    mod wave7_helpers;
    mod wave7_offence_parser_fixes;
    mod wave8_accuracy_fixes;
    mod wave8_fixes;
}
