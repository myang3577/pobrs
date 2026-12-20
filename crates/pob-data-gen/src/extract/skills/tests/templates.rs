//! Template statements that do not require client tables.

use std::path::Path;

use super::super::gem_list::ExportedGems;
use super::super::rules::GlobalTables;
use super::super::syntax::Value;
use super::super::template::{Directives, Template};

const GLOBALS: &str =
    "[mod_flags]\nAttack = 1\n[keyword_flags]\nHit = 1\n[skill_types]\nArea = 1\nNOT = 2\n";
const START: &str = "return function(skills, mod, flag, skill)\n";

struct AuthoredOnly;

impl Directives for AuthoredOnly {
    fn run(&mut self, name: &str, _args: &str, _out: &mut Template<'_>) -> Result<(), String> {
        Err(format!("unexpected directive {name}"))
    }

    fn base_mods(&mut self) -> Result<&mut Vec<Value>, String> {
        Err("no open skill".to_owned())
    }

    fn gems(&self) -> &ExportedGems {
        unreachable!("authored template has no gem rows")
    }
}

#[test]
fn global_references_report_the_template_path_and_line() -> Result<(), String> {
    let globals = GlobalTables::parse(GLOBALS)?;
    let path = Path::new("data-src/poe2/skills/sup_int.txt");
    let prefix = format!(
        "{START}-- SkillType.Ignored\n--[=[ ModFlag.Ignored ]=]\nskills[\"SupportExample\"] = {{\n\
                          description = \"KeywordFlag.Ignored\",\n"
    );
    let read = |fields: &str| {
        Template::new(&globals).read(
            path,
            &format!("{prefix}{fields}\n}}\nend"),
            &mut AuthoredOnly,
        )
    };
    read("requireSkillTypes = { SkillType.Area, SkillType[\"NOT\"] },")?;
    for (field, name) in [
        (
            "excludeSkillTypes = { SkillType.Area, SkillType.CreepingChill },",
            "SkillType.CreepingChill",
        ),
        (
            "baseMods = { mod(\"Damage\", \"INC\", 10, ModFlag.Spell) },",
            "ModFlag.Spell",
        ),
        (
            "baseMods = { mod(\"Damage\", \"INC\", 10, 0, KeywordFlag.Fire) },",
            "KeywordFlag.Fire",
        ),
    ] {
        assert_eq!(
            read(field),
            Err(format!(
                "data-src/poe2/skills/sup_int.txt:6: unknown {name}"
            ))
        );
    }
    Ok(())
}

#[test]
fn a_syntax_error_reports_the_line_of_the_bad_token() -> Result<(), String> {
    let globals = GlobalTables::parse(GLOBALS)?;
    let source = format!(
        r#"{START}skills["Example"] = {{
    name = "Example",
    levels = {{
        [1] = {{ 10, 20 }},
        [2] = {{ 1 + 2 }},
    }},
}}
end"#
    );
    assert_eq!(
        Template::new(&globals).read(Path::new("act_int.txt"), &source, &mut AuthoredOnly),
        Err(r#"act_int.txt:6: expected "}", got "+""#.to_owned())
    );
    Ok(())
}

#[test]
fn a_duplicate_skill_definition_names_the_template_and_skill() -> Result<(), String> {
    let globals = GlobalTables::parse(GLOBALS)?;
    let mut template = Template::new(&globals);
    let source = format!("{START}skills[\"Fireball\"] = {{\n}}\nend");
    template.read(Path::new("act_int.txt"), &source, &mut AuthoredOnly)?;
    assert_eq!(
        template.read(Path::new("other.txt"), &source, &mut AuthoredOnly),
        Err("other.txt:2: duplicate skill id \"Fireball\"".to_owned())
    );
    Ok(())
}

#[test]
fn skips_nested_callbacks_and_keeps_sparse_level_values() -> Result<(), String> {
    let globals = GlobalTables::parse(GLOBALS)?;
    let mut template = Template::new(&globals);
    let source = format!(
        r#"{START}
skills["Example"] = {{
    preDamageFunc = function(activeSkill)
        if activeSkill then for i = 1, 2 do callUnknown("end") end end
        local callback = function() repeat f() until done end
    end,
    levels = {{ [3] = {{ 10, nil, 30 }} }},
}}
end
"#
    );
    template.read(Path::new("act_int.txt"), &source, &mut AuthoredOnly)?;
    let skills = template.finish();
    let skill = skills.get("Example").ok_or("missing skill")?;
    assert_eq!(skill.get("preDamageFunc"), &Value::Function);
    let row = skill.get("levels").table()?.at(3).table()?;
    assert_eq!(row.ipairs().count(), 1);
    assert_eq!(row.last_index(), 3);
    assert_eq!(row.at(3).number()?.to_bits(), 30.0_f64.to_bits());
    Ok(())
}
