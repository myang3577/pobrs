# Overlay Tool Review

The in-game overlay of `pobrs` has the same job as two other tools. This review finds their bug
fixes and new features that `pobrs` lacks. The result is a list for the owner. Never copy code, and
change nothing in the overlay before the owner chooses.

## Reviewed commits

| Tool               | Game  | Repository                  | Reviewed up to                             |
| ------------------ | ----- | --------------------------- | ------------------------------------------ |
| Awakened PoE Trade | PoE 1 | `SnosMe/awakened-poe-trade` | `038ff623408d164779df060ea067bf66323ef439` |
| Exiled Exchange 2  | PoE 2 | `Kvan7/Exiled-Exchange-2`   | `5b794ed75dd9cc54e4bfa8b3a6db92120626818f` |

Move a commit forward only after the owner decided on each item of the list. Until then, the next
review must find the open items again.

## Not wanted

The owner decided against these. Do not list them again:

- Login, private leagues, and listings that are not instant buyout
- Seller names, whispers, and `@last` commands
- Price predictions from poeprices.info
- Stash search, map check, and item search
- Cheat sheets, timers, counters, notes, and item logs
- Game languages other than English, and Linux
- A filter for maps and waystones with 8 or more mods
- A button or a key that opens the item in FilterBlade
- A filter that leaves out the items that are corrupted twice

Add each rejected item here, with the reason of the owner.

## Steps

1. Clone both repositories into a new temporary folder, without the file contents:

   ```sh
   git clone --filter=blob:none --no-checkout https://github.com/<repository>.git <folder>
   ```

   Do not search such a clone with `git log -S`: it downloads each old file one at a time.

2. Read the code changes after the reviewed commit, on the default branch:

   ```sh
   git log -p --no-merges --reverse <reviewed>..origin/HEAD -- \
     renderer/src main/src ':!*.json' ':!*.ndjson'
   ```

3. Read the bug reports that were closed in the same time (`gh api`, `state=closed`). Many have the
   text of the item, which is the best test.
4. Drop what has no effect on `pobrs`: version numbers, data updates, docs, translations, the code
   of their own windows and settings, and everything under "Not wanted".
5. Compare each other change with our code: `crates/pob-session/src/import/trade/`,
   `crates/pob-session/src/views/items/clipboard/`, `crates/pob-session/src/poe_ninja/`, and
   `crates/pob-desktop/src/windows/overlay/`. A search for a word is not enough to say that
   something is missing or works:
   - Run the item text through `PriceCheck` in a temporary test, and read the filters and the
     query. `tests/mod.rs` of `price_check` has the helpers `check_text` and `summary`. Remove the
     test after the review.
   - Compare the keys with the filters of the trade site:
     `https://www.pathofexile.com/api/<trade|trade2>/data/filters`.
   - Look at each property line of the text. The price check says nothing about a property that it
     does not know.
6. Report a table: the change with a link, what `pobrs` does now, how this was checked, and a
   recommendation (add, skip, or needs a test in the game). Put wrong prices first. Say which item
   texts are from the game and which are written by hand.
7. Ask the owner which items to add. Then:
   - Open PRs for the chosen items, apart from a Path of Building sync. Write them from scratch,
     each with a test. Name the source of an item text in the `NOTICE.md` of the test fixtures.
   - Update "Reviewed commits" and "Not wanted" in the first of these PRs, or in a PR of its own
     when the owner chose nothing.
