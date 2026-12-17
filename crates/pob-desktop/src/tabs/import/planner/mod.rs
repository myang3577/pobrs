//! Export of a `PoE` 2 build to the build planner of the game (upstream `ImportTab.lua`).

mod folder;
mod messages;
mod render;

use gpui::{App, AppContext, Context, Entity, Global, Subscription, Task, Window};
use pob_app::{BuildPlannerSets, BuildPlannerText, build_planner_display_path};
use pob_workbench::BuildView;
use pob_workbench::library::build_planner::{loadout_response, single_file_response};
use rubigo::{Select, SelectEntry, SelectEvent, TextArea, TextInput, TextInputEvent};

use crate::workbench::WorkbenchStore;
pub use messages::Overwrite;
use messages::{PathForm, PlannerMessage, directory, folder_message};

const NAME_PLACEHOLDER: &str = "Unnamed Build";
const AUTHOR_PLACEHOLDER: &str = "Author";
/// The longest path that upstream accepts.
const MAX_PATH_LENGTH: usize = 260;
/// Position or ID of a set when the build has none.
const FIRST_SET: u32 = 1;

/// The directory of the build planner files of the game, which the app reads from the home
/// directory at start.
pub struct BuildPlannerDir(pub String);

impl Global for BuildPlannerDir {}

/// The sets of a build, which select the first sets again when they change.
type SetsKey = [Vec<(u32, String)>; 3];

fn sets_key(build: &BuildView) -> SetsKey {
    let sets = &build.sets;
    [
        sets.tree_specs
            .iter()
            .map(|s| (s.id, s.title.clone()))
            .collect(),
        sets.skill_sets
            .iter()
            .map(|s| (s.id, s.title.clone()))
            .collect(),
        sets.item_sets
            .iter()
            .map(|s| (s.id, s.title.clone()))
            .collect(),
    ]
}

fn or_placeholder(value: &str, placeholder: &str) -> String {
    if value.is_empty() {
        placeholder.to_owned()
    } else {
        value.to_owned()
    }
}

/// The controls of the section. The tab keeps them when the user opens another tab.
pub struct PlannerSection {
    store: Entity<WorkbenchStore>,
    name: Entity<TextInput>,
    author: Entity<TextInput>,
    description: Entity<TextArea>,
    path_input: Entity<TextInput>,
    set_selects: [Entity<Select>; 3],
    sets: BuildPlannerSets,
    sets_key: Option<SetsKey>,
    generation: Option<u64>,
    path: String,
    /// The build name and tree spec that the path follows.
    path_source: Option<(String, u32)>,
    show_full_path: bool,
    message: Option<PlannerMessage>,
    path_task: Option<Task<()>>,
    action_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl PlannerSection {
    /// Creates the section for the build of `store`.
    pub fn new(store: Entity<WorkbenchStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| TextInput::new(window, cx).placeholder(NAME_PLACEHOLDER));
        let author = cx.new(|cx| TextInput::new(window, cx).placeholder(AUTHOR_PLACEHOLDER));
        let description = cx.new(|cx| {
            TextArea::new(window, cx)
                .aria_label("Description:")
                .rows(4)
                .lined()
                .mono()
        });
        let path_input = cx.new(|cx| TextInput::new(window, cx));
        let set_selects = ["planner-tree", "planner-skill", "planner-item"]
            .map(|id| cx.new(|cx| Select::new(id, Vec::new(), cx)));
        let mut subscriptions = vec![
            cx.observe(&store, |this, _, cx| this.sync(cx)),
            cx.subscribe(&name, |this, _, event, cx| {
                if *event == TextInputEvent::Change {
                    this.follow_name(cx);
                }
            }),
            cx.subscribe(&path_input, |this, input, event, cx| {
                if *event == TextInputEvent::Change {
                    this.edit_path(&input, cx);
                }
            }),
        ];
        for (kind, select) in set_selects.iter().enumerate() {
            subscriptions.push(cx.subscribe(select, move |this, _, event, cx| {
                if let SelectEvent::Change(index) = event {
                    this.pick_set(kind, *index, cx);
                }
            }));
        }
        let mut section = Self {
            store,
            name,
            author,
            description,
            path_input,
            set_selects,
            sets: BuildPlannerSets {
                tree_spec: FIRST_SET,
                skill_set: FIRST_SET,
                item_set: FIRST_SET,
            },
            sets_key: None,
            generation: None,
            path: String::new(),
            path_source: None,
            show_full_path: false,
            message: None,
            path_task: None,
            action_task: None,
            _subscriptions: subscriptions,
        };
        section.sync(cx);
        section
    }

    /// The directory of the build planner files. `None` when the home directory is unknown.
    fn dir(cx: &App) -> Option<String> {
        cx.try_global::<BuildPlannerDir>().map(|dir| dir.0.clone())
    }

    /// The build name field.
    #[must_use]
    pub const fn name_input(&self) -> &Entity<TextInput> {
        &self.name
    }

    /// The save path.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The save path with the game directory shortened, as the section shows it.
    #[must_use]
    pub fn display_path(&self, cx: &App) -> String {
        Self::dir(cx).map_or_else(
            || self.path.clone(),
            |dir| build_planner_display_path(&self.path, &dir),
        )
    }

    /// The popup of the last action.
    #[must_use]
    pub fn message_text(&self) -> Option<(&'static str, &str)> {
        self.message.as_ref().map(|m| (m.title, m.text.as_str()))
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let (generation, key) = {
            let store = self.store.read(cx);
            (store.build_generation(), store.build().map(sets_key))
        };
        if self.generation != Some(generation) {
            self.generation = Some(generation);
            self.reset(cx);
        }
        if key.is_some() && key != self.sets_key {
            self.sets_key = key;
            self.select_first_sets(cx);
        }
        self.follow_name(cx);
        cx.notify();
    }

    /// Starts a fresh form for a new build.
    fn reset(&mut self, cx: &mut Context<Self>) {
        for input in [&self.name, &self.author, &self.path_input] {
            input.update(cx, |input, cx| input.set_text("", cx));
        }
        self.description
            .update(cx, |area, cx| area.set_text("", cx));
        self.path.clear();
        self.path_source = None;
        self.show_full_path = false;
        self.message = None;
        self.sets_key = None;
    }

    /// Upstream selects the first set of each kind when the sets of the build change.
    fn select_first_sets(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.sets_key.clone() else {
            return;
        };
        let firsts = key
            .each_ref()
            .map(|sets| sets.first().map_or(FIRST_SET, |(id, _)| *id));
        self.sets = BuildPlannerSets {
            tree_spec: firsts[0],
            skill_set: firsts[1],
            item_set: firsts[2],
        };
        for (select, sets) in self.set_selects.iter().zip(key) {
            let entries = sets
                .into_iter()
                .map(|(_, title)| SelectEntry::option(title))
                .collect();
            select.update(cx, |select, cx| {
                select.set_entries(entries, cx);
                select.set_selected(Some(0), cx);
            });
        }
    }

    fn pick_set(&mut self, kind: usize, index: usize, cx: &mut Context<Self>) {
        let Some(id) = self
            .sets_key
            .as_ref()
            .and_then(|key| key[kind].get(index))
            .map(|(id, _)| *id)
        else {
            return;
        };
        match kind {
            0 => self.sets.tree_spec = id,
            1 => self.sets.skill_set = id,
            _ => self.sets.item_set = id,
        }
        self.follow_name(cx);
        cx.notify();
    }

    /// The save path follows the build name and the tree spec, in the directory of the path.
    fn follow_name(&mut self, cx: &mut Context<Self>) {
        let name = or_placeholder(self.name.read(cx).text(), NAME_PLACEHOLDER);
        let source = (name.clone(), self.sets.tree_spec);
        if self.path_source.as_ref() == Some(&source) {
            return;
        }
        let Some(dir) = Self::dir(cx) else {
            return;
        };
        self.path_source = Some(source);
        let tree_spec = self.sets.tree_spec;
        let current = (!self.path.is_empty()).then(|| self.path.clone());
        let query = self.store.read(cx).query(
            move |workbench| {
                workbench.build_planner_file_path(&dir, &name, tree_spec, current.as_deref())
            },
            cx,
        );
        self.path_task = Some(cx.spawn(async move |this, cx| {
            if let Ok(path) = query.await {
                let _ = this.update(cx, |this, cx| this.set_path(path, cx));
            }
        }));
    }

    fn set_path(&mut self, path: String, cx: &mut Context<Self>) {
        if self.path_input.read(cx).text().as_ref() != path {
            self.path_input
                .update(cx, |input, cx| input.set_text(path.clone(), cx));
        }
        self.path = path;
        cx.notify();
    }

    fn edit_path(&mut self, input: &Entity<TextInput>, cx: &mut Context<Self>) {
        let text = input.read(cx).text().to_string();
        if text.chars().count() > MAX_PATH_LENGTH {
            let limited: String = text.chars().take(MAX_PATH_LENGTH).collect();
            input.update(cx, |input, cx| input.set_text(limited, cx));
            return;
        }
        self.path = text;
        cx.notify();
    }

    /// Shows the editable full path instead of the save location.
    pub fn set_show_full_path(&mut self, show: bool, cx: &mut Context<Self>) {
        self.show_full_path = show;
        cx.notify();
    }

    fn planner_text(&self, cx: &App) -> BuildPlannerText {
        let generated_item_text = self
            .store
            .read(cx)
            .build()
            .is_some_and(|b| b.build_planner.generated_item_text);
        BuildPlannerText {
            name: or_placeholder(self.name.read(cx).text(), NAME_PLACEHOLDER),
            author: or_placeholder(self.author.read(cx).text(), AUTHOR_PLACEHOLDER),
            description: self.description.read(cx).text().to_string(),
            generated_item_text,
        }
    }

    /// The path as messages show it.
    fn shown_path(&self, cx: &App) -> String {
        match PathForm::of(self.show_full_path) {
            PathForm::Full => self.path.clone(),
            PathForm::Short => self.display_path(cx),
        }
    }

    /// Exports the selected sets (`Selected`) or every loadout, overwriting existing files when
    /// `overwrite` is set.
    pub fn export(&mut self, what: Overwrite, overwrite: bool, cx: &mut Context<Self>) {
        let Some(dir) = Self::dir(cx) else {
            return;
        };
        let text = self.planner_text(cx);
        let path = self.path.clone();
        let sets = self.sets;
        let target = self.shown_path(cx);
        let form = PathForm::of(self.show_full_path);
        let query = self.store.read(cx).query(
            move |workbench| {
                Ok(match what {
                    Overwrite::Selected => single_file_response(
                        workbench.export_build_planner_file(&dir, path, &text, sets, overwrite),
                    ),
                    Overwrite::Loadouts => loadout_response(
                        workbench.export_build_planner_loadouts(&dir, &path, &text, overwrite),
                    ),
                })
            },
            cx,
        );
        self.action_task = Some(cx.spawn(async move |this, cx| {
            let Ok(result) = query.await else {
                return;
            };
            let message = match what {
                Overwrite::Selected => messages::selected_message(result, &target),
                Overwrite::Loadouts => messages::loadouts_message(result, form),
            };
            let _ = this.update(cx, |this, cx| {
                this.message = Some(message);
                cx.notify();
            });
        }));
    }

    /// Opens the folder of the save path in the file manager.
    pub fn open_folder(&mut self, cx: &mut Context<Self>) {
        let dir = directory(&self.path).to_owned();
        let shown = directory(&self.shown_path(cx)).to_owned();
        let opened = cx
            .background_executor()
            .spawn(async move { folder::open(&dir) });
        self.action_task = Some(cx.spawn(async move |this, cx| {
            if let Err(err) = opened.await {
                let _ = this.update(cx, |this, cx| {
                    this.message = Some(folder_message(&shown, &err.to_string()));
                    cx.notify();
                });
            }
        }));
    }

    /// Closes the popup of the last action.
    pub fn close_message(&mut self, cx: &mut Context<Self>) {
        self.message = None;
        cx.notify();
    }

    /// Runs the export of the popup again and overwrites the files.
    pub fn overwrite(&mut self, cx: &mut Context<Self>) {
        if let Some(what) = self.message.take().and_then(|m| m.overwrite) {
            self.export(what, true, cx);
        }
        cx.notify();
    }
}
