//! The Overview page: how much damage the build does, how large a hit it survives, and what the
//! user has to fix, with the way to each page that changes it.
//!
//! The panels show facts from the build view, which the page reads again after each edit.

mod damage;
mod defenses;
mod gear;
mod hover;
mod layout;
mod main_skill;
mod parts;
mod problems;
mod survival;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{App, Context, Entity, EventEmitter, Pixels, ScrollHandle, Subscription, px};
use pob_session::BuildView;

use crate::dialogs::quick_switcher::SwitcherTarget;
use crate::session::SessionController;
use damage::Damage;
use defenses::Defenses;
use gear::GearItem;
use hover::GearHover;
use main_skill::MainSkill;
use problems::Problem;
use survival::Survival;

/// What a button of the page asks of the shell.
#[derive(Debug, Clone)]
pub enum OverviewEvent {
    /// Go to the place where the user sees or changes the subject.
    Open(SwitcherTarget),
    /// Convert a copy of the passive tree to the current tree version.
    ConvertTree,
}

/// What the page shows of one revision of the build.
struct Facts {
    /// Why the page has no numbers. `None` for a calculated build.
    uncalculated: Option<Uncalculated>,
    damage: Option<Damage>,
    survival: Option<Survival>,
    problems: Vec<Problem>,
    main_skill: Option<MainSkill>,
    gear: Vec<GearItem>,
    defenses: Defenses,
}

/// The character of a build that game data did not calculate.
struct Uncalculated {
    character: String,
    points: String,
}

impl Uncalculated {
    fn of(build: &BuildView) -> Self {
        let class = build
            .ascend_class_name
            .as_ref()
            .filter(|name| *name != "None")
            .or(build.class_name.as_ref())
            .map_or("character", String::as_str);
        Self {
            character: format!("Level {} {class}", build.level),
            points: match build.allocated_nodes.len() {
                1 => "1 allocated passive".to_owned(),
                count => format!("{count} allocated passives"),
            },
        }
    }
}

/// The Overview page.
pub struct OverviewTab {
    session: Entity<SessionController>,
    /// The facts and the build revision that they are of.
    facts: Option<(u64, Rc<Facts>)>,
    /// The width of the page when it last painted, which picks the columns.
    width: Rc<Cell<Pixels>>,
    scroll: ScrollHandle,
    hover: GearHover,
    _subscription: Subscription,
}

impl EventEmitter<OverviewEvent> for OverviewTab {}

impl OverviewTab {
    /// The overview of the active build of `session`.
    pub fn new(session: Entity<SessionController>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&session, |tab, _, cx| {
            tab.refresh_hover(cx);
            cx.notify();
        });
        Self {
            session,
            facts: None,
            width: Rc::new(Cell::new(px(0.))),
            scroll: ScrollHandle::new(),
            hover: GearHover::default(),
            _subscription: subscription,
        }
    }

    /// The facts of the active build. An edit replaces them.
    fn facts(&mut self, cx: &App) -> Option<Rc<Facts>> {
        let session = self.session.read(cx);
        let revision = session.build_revision();
        if let Some((of, facts)) = &self.facts
            && *of == revision
        {
            return Some(Rc::clone(facts));
        }
        let build = session.build()?;
        let facts = Rc::new(Facts {
            uncalculated: (!build.evaluated).then(|| Uncalculated::of(build)),
            damage: Damage::of(build),
            survival: Survival::of(build),
            problems: problems::problems(build),
            main_skill: MainSkill::of(build),
            gear: gear::gear(build, session.build_session()),
            defenses: Defenses::of(build),
        });
        self.facts = Some((revision, Rc::clone(&facts)));
        Some(facts)
    }
}

/// `text` with a capital first letter.
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// `words` as a list in a sentence: `fire, cold and chaos`.
fn listed(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [word] => (*word).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}
