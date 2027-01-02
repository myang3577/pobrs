# Spawn Weight Review

The PoE 2 client has only 0 and 1 as spawn weights. The Database page takes estimated weights from
Craft of Exile (`data-src/spawn_weights_poe2.json`). They come from tests of players with the
recombinator and can change without a new client build or a new upstream commit. PoE 1 has its real
weights in the client and needs no review.

## Permission

Craft of Exile states no license for its data. The file is not in the repository until Craft of
Exile allows it. If the file does not exist, skip this review and say so. Do not add the file
before the owner confirms the permission.

## Steps

1. Run the update:

   ```sh
   mise exec -- task update:spawn-weights
   ```

   It reads the current patch of `https://beta.craftofexile.com`, replaces the file, and prints a
   report. If the site or its format changed, the task fails: report this to the owner.

2. Read the report. Each item class has these lists:
   - `changed`: the old and the new weight of a modifier.
   - `added` and `removed`: modifiers that got or lost a weight.
   - `unknown`: modifiers that the class can roll and that have no weight. Such a class has no odds
     on the page.
3. If the three lists `changed`, `added`, and `removed` are empty for all classes, restore the file
   and report that there is nothing new.
4. Report a table: the old and the new patch, the number of changes of each item class, the largest
   changes, and the classes with unknown weights. Say so when a class lost its odds.
5. Export the data with `task export:data`, run `task format`, `task lint`, and `task test`, and open
   a PR of its own, apart from a Path of Building sync.
