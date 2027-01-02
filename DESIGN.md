---
name: pobrs
description: Dense, readable build planner for Path of Exile 1 and Path of Exile 2
colors:
  background: "#12161c"
  surface: "#1a2029"
  raised: "#263040"
  raised-hover: "#303c4f"
  hairline: "#2a3442"
  border-strong: "#3b485b"
  text: "#e9eef5"
  text-muted: "#a3afbf"
  text-dim: "#8b98aa"
  accent: "#5aa2ff"
  accent-hover: "#7bb5ff"
  on-accent: "#08101c"
  gain: "#55cf8a"
  loss: "#ff8576"
  warning: "#f2c14e"
  poe1: "#e3b567"
  poe2: "#74bfe0"
typography:
  title:
    fontFamily: "Barlow Semi Condensed"
    fontSize: "20px"
    fontWeight: 600
    lineHeight: 1.3
  heading:
    fontFamily: "Barlow Semi Condensed"
    fontSize: "16px"
    fontWeight: 600
    lineHeight: 1.3
  body:
    fontFamily: "Barlow"
    fontSize: "15px"
    lineHeight: 1.3
    fontFeature: "tnum"
  compact:
    fontFamily: "Barlow"
    fontSize: "14px"
    lineHeight: 1.3
    fontFeature: "tnum"
  small:
    fontFamily: "Barlow"
    fontSize: "13px"
    lineHeight: 1.3
    fontFeature: "tnum"
  code:
    fontFamily: "Geist Mono"
    fontSize: "15px"
    lineHeight: 1.3
rounded:
  control: "6px"
  panel: "8px"
spacing:
  xxs: "2px"
  xs: "4px"
  sm: "6.4px"
  md: "8px"
  lg: "12.8px"
  xl: "16px"
components:
  button:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.text}"
    rounded: "{rounded.control}"
    padding: "6px 12px"
  button-hover:
    backgroundColor: "{colors.raised-hover}"
  button-primary:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.on-accent}"
    rounded: "{rounded.control}"
    padding: "6px 12px"
  button-primary-hover:
    backgroundColor: "{colors.accent-hover}"
  panel:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.panel}"
---

# Design System: pobrs

The values come from `Theme::splits` in `crates/rubigo/src/theme/splits.rs`. The colors of stats,
gems, and status are in `crates/pob-desktop/src/widgets/colors.rs`. When this file and the code
differ, the code is correct.

## Overview

The name of the look is Splits, from the split times of a race: each number shows its change from a
known point. The app is for a player who tunes a build for hours. Numbers come first, then the
place to change them. The app around the numbers is quiet, blue-gray, and flat.

The app interface and the game art are two layers. Item cards, tooltips, gems, runes, portraits,
and the passive tree keep the look of the game. The app interface never copies that look.

**Key characteristics:**

- Dark blue-gray surfaces in three steps, with one blue accent.
- Filled controls, so that a button never looks like text.
- An icon with its own color for each page and each subject.
- Digits of one width, so that numbers in a column line up.

## Colors

### Primary

- **Accent** (#5aa2ff): the main action of a page or dialog, the selected choice, and the focus
  ring.

### Neutral

- **Background** (#12161c): the window and the inside of a field.
- **Surface** (#1a2029): panels, the rail, and the header.
- **Raised** (#263040): buttons and chips.
- **Hairline** (#2a3442) and **strong border** (#3b485b): panel lines and overlay lines.
- **Text** (#e9eef5), **muted text** (#a3afbf), and **dim text** (#8b98aa).

### Meaning

- **Gain** (#55cf8a), **loss** (#ff8576), and **warning** (#f2c14e). The warning color also marks
  unsaved work.
- **Path of Exile 1** (#e3b567) and **Path of Exile 2** (#74bfe0) mark the game of a document.
- Each page of the rail has a hue (`Page::hue`).
- Damage types, attributes, and rarities use the colors of the game (`tone_color`).

### Named Rules

**The Sign Rule.** A change always shows its sign or its words, and not only its color.

**The One Accent Rule.** A page has at most one accent-filled action for each task.

## Typography

The app shows all lengths, text and controls alike, 1.1 times as large as they are here. The user
can zoom from there. A page must work at a width of 1,000 design pixels.

**Headings:** Barlow Semi Condensed. **Text:** Barlow. **Codes:** Geist Mono. **Game cards:**
Fontin SmallCaps, the font of the game. The app bundles the four families.

Use the font of the game only for what is a tooltip in the game: the cards of items, gems,
passives, keywords, and orbs. Lists, tables, and controls keep Barlow, because its digits line up.

### Hierarchy

- **Title** (600, 20px): page titles and dialog titles.
- **Heading** (600, 16px): panel titles.
- **Body** (15px): text and controls.
- **Compact** (14px): the header and compact controls.
- **Small** (13px): tooltips and secondary lines.

The main number of a group in the stats list is 20px.

## Layout

From left to right: the rail (172px, or 54px when it is collapsed to its icons), the stats list
(284px), and the page. The header (56px) is above the stats list and the page.

- The library pages (Builds and Atlas trees) have a centered column of at most 1112px.
- The other pages fill the width. They change their column count by the width of the page, and not
  of the window.
- Content that belongs to one subject is in one panel.

## Elevation & Depth

Depth comes from the three surface steps and a hairline. Panels have no shadow. Popovers, menus,
and dialogs use the strong border. A dialog also dims the window.

## Shapes

Controls have a radius of 6px, and panels and overlays 8px. Chips are pills. Game art keeps its own
shape.

## Components

- **Button:** always filled. An icon-only button needs an accessible name and a tooltip. A disabled
  control has 50% opacity.
- **Panel:** a title with a colored icon or a picture from the game, and actions at the right side of
  the title.
- **Chip:** a count, a folder, or a changed option.
- **Segmented control:** two or more views of the same content.
- **Rail entry:** an icon in the hue of the page before its name. A dot means unsaved work.
- **Game:** its Divine Orb, gold for PoE 1 and silver for PoE 2, before its name.
- **Notice:** a toast for five seconds. An error stays above the page until the user dismisses it.
- **Stats row:** the name, the value, and the change since the pin. A click opens the breakdown,
  and Mod+click opens the stat in Calcs.
- **Focus:** a 2px accent ring on each control that has the keyboard focus.

## Do's and Don'ts

### Do

- **Do** use a control of `rubigo` before you make a new one.
- **Do** use the art of the game for items, gems, runes, classes, charges, buffs, and ailments, and
  a Lucide icon for the app.
- **Do** say what to do next on an empty page.
- **Do** write text as a player says it: short, with contractions, and with the words of the game.
  "Biggest upgrade in this list", not "The largest gain of the listed items for the stat".
- **Do** check a page with a build of each game.

### Don't

- **Don't** put text without a fill where the user can click a command.
- **Don't** restyle game art, item cards, or in-game tooltips.
- **Don't** add an Options dialog. Select one good default.
- **Don't** add a color that has no meaning.
- **Don't** add text that says what the screen already shows, such as the order of a sorted list.
