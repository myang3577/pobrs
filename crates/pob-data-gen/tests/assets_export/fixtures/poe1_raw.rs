//! The intermediate `JSON` of the `PoE 1` asset export: the upstream art of each tree version and
//! the legion art.

use super::POE1_OTHER_TREE_CATEGORIES;

/// The upstream `sprites.lua` art of a tree version without a GGG export. The sheets are
/// `skills-3.png` and `jewel-3.png`. It names no standalone images.
const POE1_UPSTREAM_TREE_JSON: &str = r#"{
  "sprites": {
    "normalActive": {
      "filename": "https://web.poecdn.com/image/passive-skill/skills-3.png?abcd",
      "w": 2, "h": 2,
      "coords": { "Art/a.png": { "x": 0, "y": 0, "w": 2, "h": 2 } }
    },
    "jewel": {
      "filename": "https://web.poecdn.com/image/passive-skill/jewel-3.png?1234",
      "w": 2, "h": 2,
      "coords": { "JewelBlue": { "x": 0, "y": 0, "w": 2, "h": 2 } }
    }
  },
  "extra_images": [{ "x": 1.0, "y": 2.0, "image": "Art/Str.png" }],
  "assets": []
}"#;

/// The intermediate `JSON` of the `PoE 1` fixture: `3_29` has upstream sprites, one
/// `skills-3.png` sprite in each of [`POE1_OTHER_TREE_CATEGORIES`], and `3_30` has a GGG export,
/// so it has only the names of its standalone images.
pub(crate) fn poe1_raw_json() -> String {
    let others: Vec<String> = POE1_OTHER_TREE_CATEGORIES
        .iter()
        .map(|category| {
            format!(
                r#""{category}": {{ "filename": "skills-3.png",
                   "coords": {{ "{category}": {{ "x": 0, "y": 0, "w": 1, "h": 1 }} }} }}"#
            )
        })
        .collect();
    let upstream_tree = POE1_UPSTREAM_TREE_JSON.replacen(
        r#""sprites": {"#,
        &format!(r#""sprites": {{ {},"#, others.join(",")),
        1,
    );
    format!(
        r#"{{
  "game": "poe1",
  "upstream_commit": "pin1",
  "trees": {{ "3_29": {upstream_tree}, "3_30": {{ "assets": [] }} }},
  "legion_sprites": {{
    "treeAssets": [{{
      "filename": "legion-art.png",
      "coords": {{ "AbyssOrbit1": {{ "x": 0, "y": 0, "w": 2, "h": 2 }} }}
    }}]
  }}
}}"#
    )
}
