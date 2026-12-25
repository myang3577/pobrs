//! The context menu of a passive tree node: allocation, node choices, the `PoE` 2 note, the jewel
//! of a socket, copy, and the wiki page.

use gpui::{App, ClipboardItem, Context, Pixels, Point, WeakEntity};
use pob_core::Game;
use pob_session::edit::tree_choices::TreeChoice;
use pob_session::views::tree::nodes::{NodeChoice, TreeNodeKind, TreeNodeView};
use pob_tree_model::path::accepts_trace_click;
use rubigo::{IconName, MenuItem};

use crate::assets::item_art::item_art_cache;
use crate::tabs::tree::choices::attribute::unlocked_attributes;
use crate::tabs::tree::overlay::socket_popover::SocketPopoverTarget;
use crate::tabs::tree::{TreeTab, TreeTabEvent};
use crate::widgets::context_menu::{
    danger_entry, item_wiki_entry, join_groups, view_entry, wiki_entry,
};

/// A menu entry that runs `run` on the tree.
fn entry(
    label: &'static str,
    icon: IconName,
    tab: &WeakEntity<TreeTab>,
    run: impl Fn(&mut TreeTab, &mut Context<TreeTab>) + 'static,
) -> MenuItem {
    view_entry(label, icon, tab, move |tab, _, cx| run(tab, cx))
}

/// The node and its state that the menu shows.
struct MenuNode {
    node: TreeNodeView,
    replaced: bool,
    allocated: bool,
    game: Game,
}

impl TreeTab {
    /// The menu of the node under the pointer at the window position `position`.
    pub(crate) fn node_menu_at(
        &mut self,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> Vec<MenuItem> {
        if self.has_open_modal() {
            return Vec::new();
        }
        let Some(id) = self.node_at(self.local(position)) else {
            return Vec::new();
        };
        self.set_hover(None, cx);
        self.node_menu(id, position, cx)
    }

    /// The menu of node `id`. "Choose jewel..." opens its picker at `position`.
    pub(crate) fn node_menu(
        &self,
        id: u32,
        position: Point<Pixels>,
        cx: &Context<Self>,
    ) -> Vec<MenuItem> {
        let Some(menu) = self.tree.as_ref().and_then(|tree| {
            let (node, replaced) = tree.build.effective_node(&tree.data, id)?;
            Some(MenuNode {
                node,
                replaced,
                allocated: tree.build.marks.allocated.contains(&id),
                game: tree.data.game,
            })
        }) else {
            return Vec::new();
        };
        let tab = cx.entity().downgrade();
        let (jewel_entries, remove_jewel) = self.jewel_entries(&menu, position, &tab, cx);
        let mut choices = self.choice_entries(&menu, &tab, cx);
        choices.extend(jewel_entries);
        join_groups([
            vec![self.allocate_entry(id, menu.allocated, &tab)],
            self.attribute_entries(&menu, &tab),
            choices,
            self.compared_tree_entries(&tab, cx),
            vec![copy_name_entry(&menu.node.name)],
            vec![self.node_wiki_entry(&menu, cx)],
            remove_jewel,
        ])
    }

    fn allocate_entry(&self, id: u32, allocated: bool, tab: &WeakEntity<Self>) -> MenuItem {
        let (label, icon) = if allocated {
            ("Unallocate", IconName::CircleMinus)
        } else {
            ("Allocate", IconName::CirclePlus)
        };
        let trace = self
            .pointer
            .trace
            .as_ref()
            .map(|trace| trace.nodes.as_slice());
        entry(label, icon, tab, move |tab, cx| {
            tab.handle_node_click(id, tab.alloc_mode, cx);
        })
        .disabled(!accepts_trace_click(
            trace.filter(|nodes| !nodes.is_empty()),
            id,
        ))
    }

    /// The attributes that a `PoE` 2 attribute node can give, with a check mark on the one it
    /// gives.
    fn attribute_entries(&self, menu: &MenuNode, tab: &WeakEntity<Self>) -> Vec<MenuItem> {
        let id = menu.node.id;
        let is_attribute = matches!(menu.node.choice, Some(NodeChoice::Attribute));
        let Some(tree) = self
            .tree
            .as_ref()
            .filter(|_| self.role.shows_active() && menu.game == Game::Poe2 && is_attribute)
        else {
            return Vec::new();
        };
        unlocked_attributes(&tree.data.attribute_options, &tree.build.marks.allocated)
            .map(|option| {
                let attr = option.attribute;
                let tab = tab.clone();
                let item = MenuItem::action(attr.name(), move |_, cx| {
                    let _ = tab.update(cx, |tab, cx| tab.choose_attribute(id, attr, cx));
                })
                .checked(menu.allocated && menu.node.name == attr.name());
                match attribute_icon(attr.name()) {
                    Some(icon) => item.icon(icon),
                    None => item,
                }
            })
            .collect()
    }

    /// The mastery effect, variant, and tattoo pickers, and the `PoE` 2 note.
    fn choice_entries(&self, menu: &MenuNode, tab: &WeakEntity<Self>, cx: &App) -> Vec<MenuItem> {
        let id = menu.node.id;
        let mut entries = Vec::new();
        let unreplaced_mastery =
            menu.game == Game::Poe1 && !menu.replaced && menu.node.kind == TreeNodeKind::Mastery;
        if unreplaced_mastery && menu.allocated {
            entries.push(entry(
                "Choose effect...",
                IconName::Sparkles,
                tab,
                move |tab, cx| tab.open_choice(id, None, cx),
            ));
        }
        // The tree of a compared build has no other node choices.
        if !self.role.shows_active() {
            return entries;
        }
        if menu.allocated && matches!(menu.node.choice, Some(NodeChoice::Variant { .. })) {
            entries.push(entry(
                "Choose effect...",
                IconName::Sparkles,
                tab,
                move |tab, cx| tab.open_choice(id, None, cx),
            ));
        }
        let tattoo = matches!(menu.node.choice, Some(NodeChoice::Tattoo { .. }));
        if menu.game == Game::Poe1 && !unreplaced_mastery && (menu.replaced || tattoo) {
            let (node, replaced) = (menu.node.clone(), menu.replaced);
            entries.push(entry("Tattoo...", IconName::Brush, tab, move |tab, cx| {
                tab.open_tattoo(id, &node, replaced, cx);
            }));
        }
        if menu.game == Game::Poe2 {
            let has_note = self
                .session
                .read(cx)
                .build()
                .is_some_and(|build| build.node_notes.contains_key(&id));
            let label = if has_note {
                "Edit note..."
            } else {
                "Add note..."
            };
            let name = menu.node.name.clone();
            entries.push(entry(label, IconName::StickyNote, tab, move |tab, cx| {
                tab.open_note_modal(id, name.clone(), cx);
            }));
        }
        entries
    }
}

/// The Lucide icon of the attributes that every attribute node gives.
fn attribute_icon(name: &str) -> Option<IconName> {
    match name {
        "Strength" => Some(IconName::BicepsFlexed),
        "Dexterity" => Some(IconName::Feather),
        "Intelligence" => Some(IconName::Brain),
        _ => None,
    }
}

/// "Copy name", which copies the name of the node.
fn copy_name_entry(name: &str) -> MenuItem {
    let name = name.to_owned();
    MenuItem::action("Copy name", move |_, cx: &mut App| {
        cx.write_to_clipboard(ClipboardItem::new_string(name.clone()));
    })
    .icon(IconName::Copy)
}

impl TreeTab {
    /// "Choose jewel..." and "Edit jewel" of an active socket, and "Remove jewel" for the end of
    /// the menu.
    fn jewel_entries(
        &self,
        menu: &MenuNode,
        position: Point<Pixels>,
        tab: &WeakEntity<Self>,
        cx: &App,
    ) -> (Vec<MenuItem>, Vec<MenuItem>) {
        let build = self.session.read(cx).build();
        let Some(build) =
            build.filter(|_| self.role.shows_active() && menu.node.kind == TreeNodeKind::Socket)
        else {
            return (Vec::new(), Vec::new());
        };
        let node_id = menu.node.id;
        let jewel = build
            .jewel_sockets
            .iter()
            .find(|socket| socket.node_id == node_id)
            .and_then(|socket| socket.item_id);
        let node_name = menu.node.name.clone();
        let generation = self.session.read(cx).build_generation();
        let choose = entry("Choose jewel...", IconName::Gem, tab, move |tab, cx| {
            tab.socket_popover.open(SocketPopoverTarget {
                node_id,
                node_name: node_name.clone(),
                position,
                generation,
                art_cache: item_art_cache(cx),
            });
            cx.notify();
        })
        .disabled(!menu.allocated);
        let Some(item_id) = jewel else {
            return (vec![choose], Vec::new());
        };
        let edit = entry("Edit jewel", IconName::SquarePen, tab, move |_, cx| {
            cx.emit(TreeTabEvent::EditItem(item_id));
        });
        let remove = danger_entry("Remove jewel", tab, move |tab, _, cx| {
            tab.session.update(cx, |session, cx| {
                let choice = TreeChoice::Jewel {
                    node_id,
                    item_id: None,
                };
                session.make_tree_choice(choice, cx);
            });
        });
        (vec![choose, edit], vec![remove])
    }

    /// The wiki page of the jewel in a socket, else of the node.
    fn node_wiki_entry(&self, menu: &MenuNode, cx: &App) -> MenuItem {
        let jewel = self.session.read(cx).build().and_then(|build| {
            let socket = build
                .jewel_sockets
                .iter()
                .find(|socket| socket.node_id == menu.node.id)?;
            let item_id = socket.item_id?;
            build.all_items.iter().find(|item| item.id == item_id)
        });
        match jewel {
            Some(item) if self.role.shows_active() => item_wiki_entry(menu.game, item),
            _ => wiki_entry(menu.game, &menu.node.name),
        }
    }
}

impl TreeTab {
    /// The copies of the tree of a compared build to the active build, as the buttons of the
    /// Compare tab do: "Copy tree to my build", and "Copy tree and use", which also makes it the
    /// active tree.
    fn compared_tree_entries(&self, tab: &WeakEntity<Self>, cx: &App) -> Vec<MenuItem> {
        let Some(compared) = self.role.compared_build() else {
            return Vec::new();
        };
        let index = compared.read(cx).active();
        [
            ("Copy tree to my build", IconName::Import, false),
            ("Copy tree and use", IconName::CircleCheck, true),
        ]
        .into_iter()
        .map(|(label, icon, activate)| {
            entry(label, icon, tab, move |tab, cx| {
                if let Some(index) = index {
                    tab.session.update(cx, |session, cx| {
                        session.run_edit(
                            move |session| session.copy_compared_spec(index, activate),
                            cx,
                        );
                    });
                }
            })
            .disabled(index.is_none())
        })
        .collect()
    }
}
