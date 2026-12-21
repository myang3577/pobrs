//! Apply the game-file directives and the authored fields of a skill template in source order.

use std::collections::BTreeMap;
use std::path::Path;

use super::gem_list::ExportedGems;
use super::lua::directive;
use super::rules::GlobalTables;
use super::syntax::{Parser, Table, Value};

pub(super) trait Directives {
    fn run(&mut self, name: &str, args: &str, out: &mut Template<'_>) -> Result<(), String>;
    fn start_template(&mut self, _name: &'static str) {}
    fn base_mods(&mut self) -> Result<&mut Vec<Value>, String>;
    fn gems(&self) -> &ExportedGems;
}

pub(super) struct Template<'g> {
    globals: &'g GlobalTables,
    skills: BTreeMap<String, Table>,
    skill: Option<(String, Table)>,
    set: Option<(i64, Table)>,
}

impl<'g> Template<'g> {
    pub(super) fn new(globals: &'g GlobalTables) -> Self {
        Self {
            globals,
            skills: BTreeMap::new(),
            skill: None,
            set: None,
        }
    }

    pub(super) const fn globals(&self) -> &'g GlobalTables {
        self.globals
    }

    pub(super) fn finish(self) -> BTreeMap<String, Table> {
        self.skills
    }

    pub(super) fn start_skill(&mut self, id: &str) -> Result<&mut Table, String> {
        if self.skill.is_some() {
            return Err(format!("skill {id} starts before the previous skill ends"));
        }
        self.skill = Some((id.to_owned(), Table::default()));
        self.skill()
    }

    pub(super) fn skill(&mut self) -> Result<&mut Table, String> {
        self.skill
            .as_mut()
            .map(|(_, table)| table)
            .ok_or_else(|| "expected an open skill".to_owned())
    }

    pub(super) fn end_skill(&mut self) -> Result<(), String> {
        if self.set.is_some() {
            return Err("unclosed stat set".to_owned());
        }
        let (id, skill) = self.skill.take().ok_or("expected an open skill")?;
        *self.add_skill(id)? = skill;
        Ok(())
    }

    pub(super) fn start_set(&mut self, index: usize) -> Result<&mut Table, String> {
        if self.set.is_some() {
            return Err("stat set starts before the previous set ends".to_owned());
        }
        self.set = Some((
            i64::try_from(index).map_err(|err| err.to_string())?,
            Table::default(),
        ));
        self.fields()
    }

    pub(super) fn fields(&mut self) -> Result<&mut Table, String> {
        if let Some((_, table)) = &mut self.set {
            return Ok(table);
        }
        self.skill
            .as_mut()
            .map(|(_, table)| table)
            .ok_or_else(|| "expected an open skill".to_owned())
    }

    pub(super) fn end_set(&mut self) -> Result<(), String> {
        let (index, set) = self.set.take().ok_or("expected an open stat set")?;
        self.skill()?.subtable("statSets")?.set(index, set);
        Ok(())
    }

    fn add_skill(&mut self, id: String) -> Result<&mut Table, String> {
        match self.skills.entry(id) {
            std::collections::btree_map::Entry::Occupied(entry) => {
                Err(format!("duplicate skill id {:?}", entry.key()))
            }
            std::collections::btree_map::Entry::Vacant(entry) => Ok(entry.insert(Table::default())),
        }
    }

    pub(super) fn read(
        &mut self,
        path: &Path,
        text: &str,
        directives: &mut dyn Directives,
    ) -> Result<(), String> {
        let mut parser = Parser::new(text, 1, self.globals)
            .map_err(|err| format!("{}: {err}", path.display()))?;
        let source_error = |line, err| format!("{}:{line}: {err}", path.display());
        for token in [
            "return", "function", "(", "skills", ",", "mod", ",", "flag", ",", "skill", ")",
        ] {
            parser
                .expect(token)
                .map_err(|err| source_error(parser.line(), err))?;
        }
        while parser.peek() != "end" {
            self.statement(&mut parser, directives)
                .map_err(|err| source_error(parser.line(), err))?;
            for (directive_line, line) in parser.embedded_directives() {
                self.run_directive(directive_line, directives)
                    .map_err(|err| source_error(line, err))?;
            }
        }
        if self.skill.is_some() {
            return Err(source_error(parser.line(), "unclosed skill".to_owned()));
        }
        parser
            .expect("end")
            .and_then(|()| parser.expect(""))
            .map_err(|err| source_error(parser.line(), err))
    }

    fn run_directive(&mut self, line: &str, directives: &mut dyn Directives) -> Result<(), String> {
        let (name, args) = directive(line).ok_or("expected a directive")?;
        if name == "baseMod" {
            let result = (|| {
                let mut parser = Parser::new(args, 1, self.globals)?;
                let value = parser.value()?;
                parser.expect("")?;
                directives.base_mods()?.push(value);
                Ok::<(), String>(())
            })();
            return result.map_err(|err| format!("#{name}: {err}"));
        }
        directives
            .run(name, args, self)
            .map_err(|err| format!("#{name}: {err}"))
    }

    fn statement(
        &mut self,
        parser: &mut Parser<'_, '_>,
        directives: &mut dyn Directives,
    ) -> Result<(), String> {
        if parser.peek().starts_with('#') {
            return self.run_directive(parser.take(), directives);
        }
        if self.skill.is_none() {
            if parser.accept("local") {
                return parser.local_function();
            }
            parser.expect("skills")?;
            parser.expect("[")?;
            // Add the skill before its body so that a duplicate id reports the id line.
            let skill = self.add_skill(parser.value()?.text()?.to_owned())?;
            parser.expect("]")?;
            parser.expect("=")?;
            *skill = parser.value()?.table()?.clone();
            return Ok(());
        }
        let (key, value) = parser.named_field(Some(&self.skills))?;
        let legacy = key == "legacy".into();
        self.fields()?.set(key, value);
        if !parser.separator() && !legacy {
            return Err(format!(
                "expected a field separator, got {:?}",
                parser.take()
            ));
        }
        Ok(())
    }
}
