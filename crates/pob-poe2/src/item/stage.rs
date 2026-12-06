//! Section tracking of in-game item text (`gameModeStage` in upstream `Item.lua`).
//!
//! In-game text has implicit lines, explicit lines, and then flavour or usage text. Upstream keeps
//! a line it cannot parse only while it is in an implicit or explicit section.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    FindImplicit,
    Implicit,
    FindExplicit,
    Explicit,
    Done,
}

/// Tracks which section of the text the parser is in.
#[derive(Debug)]
pub(super) struct StageTracker {
    stage: Stage,
    check_section: bool,
    found_implicit: bool,
    found_explicit: bool,
}

impl StageTracker {
    pub(super) const fn new() -> Self {
        Self {
            stage: Stage::FindImplicit,
            check_section: false,
            found_implicit: false,
            found_explicit: false,
        }
    }

    /// A `--------` line starts a new section.
    pub(super) const fn on_separator(&mut self) {
        self.check_section = true;
    }

    /// Moves to the next stage at the first line of a section.
    pub(super) fn on_content_line(&mut self, line: &str, item_level_seen: bool) {
        if !self.check_section {
            return;
        }
        self.check_section = false;
        self.stage = match self.stage {
            Stage::Implicit if self.found_implicit => {
                self.found_explicit = true;
                Stage::Explicit
            }
            Stage::Implicit => Stage::FindExplicit,
            Stage::Explicit if self.found_explicit => Stage::Done,
            Stage::Explicit => {
                self.found_explicit = true;
                Stage::Explicit
            }
            Stage::FindImplicit
                if item_level_seen
                    && !line.contains(" (implicit)")
                    && !line.contains(" (enchant)") =>
            {
                self.found_explicit = true;
                Stage::Explicit
            }
            other => other,
        };
    }

    /// An `Implicit: N` spec enters the explicit stage without marking an explicit section seen.
    pub(super) const fn on_implicit_count(&mut self) {
        self.stage = Stage::Explicit;
    }

    /// A `Prefixes:` line or an unknown `Name: value` line.
    pub(super) const fn on_explicit_marker(&mut self) {
        self.stage = Stage::Explicit;
        self.found_explicit = true;
    }

    /// A line flagged as implicit, enchant, or rune.
    pub(super) const fn on_implicit_line(&mut self) {
        self.found_implicit = true;
        self.stage = Stage::Implicit;
    }

    /// A line the mod parser understood.
    pub(super) const fn on_parsed_line(&mut self) {
        self.stage = match self.stage {
            Stage::FindImplicit => Stage::Implicit,
            Stage::FindExplicit | Stage::Explicit => {
                self.found_explicit = true;
                Stage::Explicit
            }
            other => other,
        };
    }

    /// A line the mod parser did not understand. Returns `true` when to keep it.
    pub(super) const fn keeps_unparsed(&mut self) -> bool {
        match self.stage {
            Stage::FindImplicit | Stage::Implicit | Stage::Explicit => true,
            Stage::FindExplicit => {
                self.stage = Stage::Done;
                false
            }
            Stage::Done => false,
        }
    }
}
