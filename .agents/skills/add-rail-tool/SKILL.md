---
name: add-rail-tool
description: >-
  Add a new tool to the pobrs page rail, or a new kind of passive tree (for example a second
  planner like the PoE 1 Atlas tree), from UI mocks to a stack of PRs. Use when planning or
  building a new rail tool, a new saved document type, a new GGG tree export, or a share-link
  codec for a new tree, when adding a second game to an existing tool, and when splitting that
  work into stacked PRs.
---

# Add a Tool to the Rail

The Atlas tool (`[Atlas k/8]` PRs) is the worked example of this flow. Read its section in
`docs/architecture.md` ("Atlas Trees") and use its files as templates. Follow `AGENTS.md` for the
worktree, lint, and PR rules.

## Rules That Do Not Change

- A tool joins the rail only when it ships. Do not add placeholder rail items for planned tools.
- Each window keeps one document per tool and game, with its own undo history and home page or
  document view. A switch of tool or game loses nothing and asks nothing. A tool always has a
  document: a new window opens each tool on a new unsaved document, not on its home page, and an
  untouched new document is not dirty.
- Each tool has a home page on the shared document list, and its documents are files in their own
  folder of the user folder (`builds/`, `atlas/`).
- The Crafting tool is the exception to the two rules above: its document is one item with no file,
  so it has no home page, no Save, and no unsaved changes.
- `Cmd+<n>` / `Ctrl+<n>` opens the page at rail position `n`. A dot on a rail item means unsaved
  changes. The close and quit prompts list each dirty tool once. The window title names the active
  tool's document and ends in `· w<N>`.
- Keep game rules separate: put the rules of each game in their own code paths, and share only
  game-neutral parts. A tool that supports only one game shows an empty state in the other game
  and never touches its session there. The Atlas tool did this for PoE 2 until it added the PoE 2
  Atlas (see "Add a Second Game to a Tool" below).

## 1. Research and Mock First

1. Find the data source and its license. For a GGG tree, use GGG's export repo (for example
   `grindinggear/atlastree-export`) at a release tag, not upstream PoB. When GGG publishes no
   export, use the game client at the pinned `client_build`. Record the facts that the
   code depends on (start node, budget, special links, choice nodes) in the tracking issue.
2. Make UI mocks before any code: the home page, the document window, the rail item, empty
   states, and dialogs. Use a canvas artifact with one board per screen. The owner picks the
   design and the names. Record each decision in the tracking issue under "Owner decisions".
3. Write one short plan per PR (goal, files, tests, checks, out of scope, branch, base) before
   the implementation starts.

## 2. Order the Stack

Put PRs that need no new data first, so they can merge while the data work waits on its pins or
art. The Atlas order was:

1. Shell changes that the tool needs (home page on the shared list, the rail).
2. The document model, its store, and its link codec (`pob-core`, `pob-build`, `pob-session`).
3. The data and art export (`pob-data-gen`, `data/`, pins).
4. The tree view (`pob-tree-model` graph and art, a canvas on the shared `TreeCanvas`).
5. The tool: planner rules, editing session, home page, document window.
6. Links: import, paste, copy, open on the website.
7. Docs and skills (this file).

Each PR title is `feat(<scope>): [<Tool> k/N] <lowercase description>`. Link the stack with
`gh stack link`, update it with merge commits only, and merge each lower branch up after a fix.

## 3. Data and Pins

1. Pin the export repo and tags in `docs/upstream-pins.toml` (see `atlas_tree_repo` and
   `atlas_trees`), with a comment that says what each key holds.
2. Export to `data/` with a `pob-data-gen` command called from `tools/data-gen/export_tree.sh`.
   For the Atlas tree (`export-atlas-tree`), the bundle schema is in
   `crates/pob-data-gen/src/tree/atlas.rs`, the conversion of GGG's JSON in
   `crates/pob-data-gen/src/tree/export/atlas/` (entry point `export_poe1_atlas_tree` in
   `tree/export/mod.rs`), and the command in `tree/export/cli.rs` and the usage text of
   `main.rs`. Export art with `tools/data-gen/export_assets.sh` into
   `data/assets/<game>/<tool>/<version>/` and a `manifest.json` section.
3. Add a default version function in `crates/pob-data-gen/src/lib.rs` and a unit test that ties it
   to the pins (see `default_atlas_trees_follow_the_target_trees`), so a league bump cannot
   forget the new tree.
4. Load it lazily in `GameData` (`crates/pob-build/src/game_data/mod.rs`, `atlas_tree`) and
   resolve art in `AssetStore` (`crates/pob-session/src/assets/`).
5. Add the new pin steps to the `sync-upstream` and `update-game-data` skills.
6. Check the export against the source data in a test (node count, start node, special links).

## 4. Document, Session, and Library

- Model: `crates/pob-build/src/atlas/` (document, JSON persistence, validation) and the rules in
  a `planner` module with tests on the committed data.
- Store: `DocumentStore` (`crates/pob-build/src/saved_builds/`) with the tool's file extension and
  folder. Add the folder to `UserFolder::open`.
- Session: `crates/pob-session/src/sessions/atlas/` (undoable edits, dirty flag, revision, save,
  save as) and a library module (`crates/pob-session/src/library/atlas_trees.rs`) so a rename or
  delete updates every open session.
- Link codec: `crates/pob-core/src/tree_url/` (decode, encode, find a link in pasted text). Test
  a round trip on a real link and reject links that only look like one.

## 5. View and Tool

1. Graph and art: `crates/pob-tree-model/src/layout/atlas.rs`,
   `crates/pob-tree-model/src/art/nodes/poe1_atlas.rs` (and `poe2_atlas.rs`), and
   `crates/pob-tree-model/src/draw/background/atlas.rs`. Reuse `TreeGraph`, the camera, the
   hit test, and the search.
2. Canvas: put the tool's canvas on the shared `TreeCanvas`
   (`crates/pob-desktop/src/tabs/tree/canvas/`), as `crates/pob-desktop/src/atlas/canvas/` does.
3. Rail: add a `Page` variant and its place in `Page::GROUPS`
   (`crates/pob-desktop/src/app/rail/page.rs`); the page keys, the View menu, and the quick
   switcher follow it. A page of the open build is a `TabId` (`tabs/mod.rs`) and needs no more. A
   tool with its own document also needs a `ToolId` variant (`app/rail/mod.rs`) and its state and
   switch code in `crates/pob-desktop/src/app/tools/`.
4. Home: implement `DocumentHome` (`crates/pob-desktop/src/home/document_home/`) on the shared
   `widgets::document_list`, as `crates/pob-desktop/src/home/atlas/` does.
5. Window: sidebar, canvas, and bars in `crates/pob-desktop/src/<tool>/`. The shell header shows
   the document (`HeaderSubject` in `header/mod.rs`, set in `app/tools/pages.rs`). Route
   Save, Save As, Undo, Redo, Mod+O, Mod+N, paste, and copy for the tool in
   `crates/pob-desktop/src/app/routing/`. Add the tool to the unsaved-changes guard
   (`app/guard.rs`, `dialogs/unsaved_changes.rs`), `QuitRevision`, and the window title
   (`app/title.rs`).

## 6. Add a Second Game to a Tool

The PoE 2 Atlas (`[PoE2 Atlas k/8]` PRs) added PoE 2 to the PoE 1 Atlas tool. Use it as the
example. Plan it as its own stack, in the order of section 2.

1. Data from the game files: when GGG publishes no export, read the local client at the pinned
   `client_build` (see "PoE 2 data" in `docs/architecture.md`). List bare versions in the pins
   without a tag, export only the newest version, and keep older versions frozen in `data/`.
   Name the new table columns in `crates/pob-data-gen/schemas/<game>.json`, and add a reader to
   `pob-game-files` for a new file format (`psg.rs`). Extend the lag test so that it covers the
   new game.
2. Data contract: add the fields of the new game to the bundle with
   `#[serde(default, skip_serializing_if = ...)]`, so the files of the first game do not change.
   Add a test that each committed bundle of the first game writes back byte for byte.
3. Own share code: when the game has no official link, define a pobrs code with its own prefix
   (`pobrs-atlas:`), a format byte, and a game byte (`crates/pob-core/src/tree_url/atlas_code.rs`).
   Give it limits on size, counts, and string lengths, reject trailing bytes, and find it in
   pasted text. Keep the official link for the game that has one, and show no "Open on the
   website" for the other game.
4. Game-aware session: the document and the session take the game (`AtlasTree::new(game, ...)`,
   `AtlasSession::new_tree(game, ...)`). The validation rejects the parts that the game does not
   have (a PoE 2 Ruthless variant, PoE 1 Master picks). A new window starts a
   document of the window game. A game switch keeps the open document and shows
   the one of the new game, or starts one (`app/tools/game_page.rs`). Opening or importing a
   document of the other game switches the window game.
5. Home filter: show both games in the tool's folder, with a `Game` column (badge), a game filter,
   and game-aware values in the other columns, as the Builds home does.
6. Remove the empty state of the second game and its tests, and update the docs and skills that
   mention it.

## 7. Folder Limits

`repoctl`'s `structlint` check allows 15 entries per folder. `crates/`,
`crates/pob-desktop/src/`, and `crates/pob-session/src/` have 15 now. Before a PR adds a file or
folder, count the entries (`ls -A <folder> | wc -l`). Put new code in an existing module
(`pob_build::atlas`, not a new crate; `pob-session/src/sessions/atlas/`, not
`pob-session/src/atlas/`), or group related modules first (the Atlas tool moved `src/instance`
into `src/install/` to make room for `src/atlas/`).

## 8. Tests and Visual Checks

- Unit tests for the codec, the export, the planner rules, and the session.
- GPUI tests in `crates/pob-desktop/src/<tool>/tests/` for the home, window, links, library
  changes across windows, and the rail (switch, dots, close and quit prompts).
- Render PNG files of the home, the document window, and the empty state from a temporary
  example and look at them before review. Do not commit the example.
- Run `mise exec -- task lint` and `mise exec -- task test` before each push.

## 9. Finish

1. Update `docs/architecture.md`: one section for the tool, plus the crate and shell bullets that
   change.
2. Update this skill and the data skills with anything the next tool needs.
3. Give the owner testing steps for the whole stack.
