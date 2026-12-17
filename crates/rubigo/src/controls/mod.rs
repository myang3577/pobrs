//! Hairline controls that use the application [`crate::Theme`].

mod button;
mod checkbox;
mod label;
mod scroll;
mod section_header;
mod tabs;
mod tooltip;

use gpui::{App, BoxShadow, ClickEvent, StyleRefinement, Styled, Window, px};

use crate::Theme;

pub use button::Button;
pub use checkbox::Checkbox;
pub use label::Label;
pub use scroll::{scroll_x, scroll_y};
pub use section_header::SectionHeader;
pub use tabs::{Tab, Tabs};
pub use tooltip::Tooltip;

type Listener<E> = Box<dyn Fn(&E, &mut Window, &mut App)>;
type ClickListener = Listener<ClickEvent>;

fn focus_ring(style: StyleRefinement, theme: &Theme) -> StyleRefinement {
    style.shadow(vec![
        BoxShadow::new(px(0.), px(0.), theme.colors.accent)
            .spread_radius(theme.border.focus_width)
            .inset(),
    ])
}
