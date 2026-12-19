//! View models of the Calcs tab: the layout of its section cards, its search, the skill group and
//! options that it calculates, and the pictures of its breakdowns.

mod layout;
mod node_preview;
mod radius;
mod search;
mod selection;

pub use layout::{
    COLUMN_GAP, COLUMN_WIDTH, CalcsLayout, CardPlacement, LayoutCard, estimate_card_height,
    layout_calc_cards, section_width_px,
};
pub use node_preview::{
    NODE_PREVIEW_RING_RADIUS, NODE_PREVIEW_SIZE, NodePreview, PreviewEdge, PreviewNode,
};
pub use radius::{
    RADIUS_PICTURE_HEIGHT, RADIUS_PICTURE_WIDTH, UNITS_PER_METER, circle_outline, world_to_screen,
};
pub use search::{label_matches_search, lua_pattern_match};
pub use selection::{
    CALC_MODE_HELP, CALC_MODES, CalcsOptions, CalcsSelection, EFFECT_ROWS, EffectRow,
    MINION_PREFIX, clamped_group_index, clamped_index, socket_group_row_label,
};
