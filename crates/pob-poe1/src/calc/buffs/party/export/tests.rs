//! Tests of the export rules that work on the text of the modifiers.

use super::finish::stacked_line;

#[test]
fn a_mine_aura_has_the_effect_of_its_mines() {
    let line = "10|Skill:X|Damage|INC|-|-|\
        type=GlobalEffect/effectStackVar=ActiveMineCount/effectType=Aura,type=Condition/var=A";
    assert_eq!(
        stacked_line(line, 3.0),
        "30|Skill:X|Damage|INC|-|-|type=GlobalEffect/effectType=Aura,type=Condition/var=A"
    );
    let plain = "10|Skill:X|Damage|INC|-|-|-";
    assert_eq!(stacked_line(plain, 3.0), plain);
}
