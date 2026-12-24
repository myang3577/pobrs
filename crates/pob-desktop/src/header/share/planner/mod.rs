//! The part of the share popover that sends a `PoE` 2 build to the build planner of the game.

mod folder;
mod name;
mod render;
mod send;
mod set_lists;

use gpui::{App, AppContext, Context, Entity, Global, Subscription, Task, Window};
use pob_build::BuildPlannerSets;
use rubigo::{Select, SelectEvent, TextArea, TextInput};

use crate::session::SessionController;
use name::default_name;
use send::Status;
use set_lists::{SetList, set_lists};

/// The author that a file without one names.
const AUTHOR_PLACEHOLDER: &str = "Author";

/// The directory of the build planner files of the game, which the app reads from the home
/// directory at start. A folder that the user chose replaces it.
pub struct BuildPlannerDir(pub String);

impl Global for BuildPlannerDir {}

/// The controls of the section. They stay when the popover closes.
pub struct PlannerSection {
    session: Entity<SessionController>,
    name: Entity<TextInput>,
    /// The name that the section gave the field. The field follows the build until the user
    /// changes it.
    default_name: String,
    author: Entity<TextInput>,
    description: Entity<TextArea>,
    /// Whether the author, the description, and the item notes show.
    is_details_open: bool,
    set_selects: [Entity<Select>; 3],
    set_lists: [SetList; 3],
    generation: Option<u64>,
    status: Option<Status>,
    task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl PlannerSection {
    /// Creates the section for the build of `session`.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| TextInput::new(window, cx).aria_label("Name in the game"));
        let author = cx.new(|cx| {
            TextInput::new(window, cx)
                .aria_label("Author")
                .placeholder(AUTHOR_PLACEHOLDER)
        });
        let description = cx.new(|cx| {
            TextArea::new(window, cx)
                .aria_label("Description")
                .like_input()
                .rows(3)
        });
        let set_selects = ["planner-tree", "planner-skill", "planner-item"]
            .map(|id| cx.new(|cx| Select::new(id, Vec::new(), cx)));
        let mut subscriptions = vec![cx.observe(&session, |this, _, cx| this.sync(cx))];
        for (kind, select) in set_selects.iter().enumerate() {
            subscriptions.push(cx.subscribe(select, move |this, _, event, cx| {
                if let SelectEvent::Change(index) = *event {
                    this.set_lists[kind].choose(index);
                    cx.notify();
                }
            }));
        }
        let mut section = Self {
            session,
            name,
            default_name: String::new(),
            author,
            description,
            is_details_open: false,
            set_selects,
            set_lists: Default::default(),
            generation: None,
            status: None,
            task: None,
            _subscriptions: subscriptions,
        };
        section.sync(cx);
        section
    }

    /// The field with the name of the build in the game.
    #[must_use]
    pub const fn name_input(&self) -> &Entity<TextInput> {
        &self.name
    }

    /// The list of the trees, the skill sets, and the item sets.
    #[must_use]
    pub const fn set_selects(&self) -> &[Entity<Select>; 3] {
        &self.set_selects
    }

    /// Shows or hides the author, the description, and the item notes.
    pub fn toggle_details(&mut self, cx: &mut Context<Self>) {
        self.is_details_open = !self.is_details_open;
        cx.notify();
    }

    /// The name of the build in the game. An empty field gives the default name.
    fn name(&self, cx: &App) -> String {
        let name = self.name.read(cx).text().trim();
        if name.is_empty() {
            self.default_name.clone()
        } else {
            name.to_owned()
        }
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let generation = session.build_generation();
        let Some((name, lists)) = session
            .build()
            .map(|build| (default_name(build), set_lists(build)))
        else {
            return;
        };
        if self.generation.replace(generation) != Some(generation) {
            self.reset(cx);
        }
        if name != self.default_name {
            let is_default = self.name.read(cx).text().as_ref() == self.default_name;
            self.name.update(cx, |field, cx| {
                field.set_placeholder(name.clone(), cx);
                if is_default {
                    field.set_text(name.clone(), cx);
                }
            });
            self.default_name = name;
        }
        for ((select, list), new) in self.set_selects.iter().zip(&mut self.set_lists).zip(lists) {
            if list.follow(new) {
                select.update(cx, |select, cx| {
                    select.set_entries(list.entries(), cx);
                    select.set_selected(list.chosen_index(), cx);
                });
            }
        }
        cx.notify();
    }

    /// Starts a fresh form for a new build.
    fn reset(&mut self, cx: &mut Context<Self>) {
        for field in [&self.name, &self.author] {
            field.update(cx, |field, cx| field.set_text("", cx));
        }
        self.description
            .update(cx, |area, cx| area.set_text("", cx));
        self.default_name.clear();
        self.status = None;
        self.task = None;
    }

    /// The sets that a file gets.
    const fn chosen_sets(&self) -> BuildPlannerSets {
        let [tree, skills, items] = &self.set_lists;
        BuildPlannerSets {
            tree_spec: tree.chosen(),
            skill_set: skills.chosen(),
            item_set: items.chosen(),
        }
    }
}
