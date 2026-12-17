use gpui::{FontWeight, Hsla, Pixels, SharedString};

/// Shared colors for surfaces, text, and lines.
#[derive(Clone, Copy, Debug)]
pub struct Colors {
    /// Window background.
    pub background: Hsla,
    /// Background of containers and overlays.
    pub surface: Hsla,
    /// Main text.
    pub text: Hsla,
    /// Secondary text.
    pub text_muted: Hsla,
    /// Low-emphasis headings.
    pub text_dim: Hsla,
    /// Accent for focus indicators.
    pub accent: Hsla,
    /// Accent for selection lines.
    pub accent_line: Hsla,
    /// Section and tab strip separators.
    pub hairline: Hsla,
    /// Overlay border.
    pub border_strong: Hsla,
    /// Invalid input indicators.
    pub danger: Hsla,
    /// Fill behind selected text.
    pub text_selection: Hsla,
}

/// State palettes for the interactive controls.
#[derive(Clone, Copy, Debug)]
pub struct Controls {
    /// Opacity of a disabled control.
    pub disabled_opacity: f32,
    /// Push button.
    pub button: ControlColors,
    /// Text colors for a destructive button.
    pub danger_text: StateColors,
    /// Check box.
    pub checkbox: ControlColors,
    /// Tab button.
    pub tab: ControlColors,
    /// Text field. The `border` channel is the bottom line; `active` is its focused color.
    pub input: ControlColors,
}

/// Three color channels for a control.
#[derive(Clone, Copy, Debug)]
pub struct ControlColors {
    /// Fill.
    pub bg: StateColors,
    /// Line.
    pub border: StateColors,
    /// Foreground.
    pub text: StateColors,
}

/// The values of one color channel across interactive states.
#[derive(Clone, Copy, Debug)]
pub struct StateColors {
    /// Idle.
    pub normal: Hsla,
    /// Pointer over the control.
    pub hover: Hsla,
    /// Pointer pressed on the control.
    pub active: Hsla,
    /// Selected or checked.
    pub selected: Hsla,
    /// Disabled.
    pub disabled: Hsla,
}

impl StateColors {
    pub(super) const fn uniform(color: Hsla) -> Self {
        Self {
            normal: color,
            hover: color,
            active: color,
            selected: color,
            disabled: color,
        }
    }
}

/// Border widths and corner radius.
#[derive(Clone, Copy, Debug)]
pub struct Border {
    /// Standard line width.
    pub width: Pixels,
    /// Standard corner radius.
    pub radius: Pixels,
    /// Keyboard focus ring width.
    pub focus_width: Pixels,
    /// Selected tab underline and focused field line width.
    pub selection_width: Pixels,
}

/// Font families, sizes, and weights.
#[derive(Clone, Debug)]
pub struct Text {
    /// Sans-serif family.
    pub family: SharedString,
    /// Monospace family.
    pub mono_family: SharedString,
    /// Body and control text size.
    pub size: Pixels,
    /// Tooltip text size.
    pub small: Pixels,
    /// Section heading text size.
    pub section: Pixels,
    /// Section heading font weight.
    pub section_weight: FontWeight,
    /// Idle tab font weight.
    pub tab_weight: FontWeight,
    /// Selected tab font weight.
    pub tab_selected_weight: FontWeight,
    /// Line height of single-line control text, relative to the font size.
    pub line_height: f32,
}

/// Spacing scale and control dimensions.
#[derive(Clone, Copy, Debug)]
pub struct Space {
    /// Tab gap.
    pub xxs: Pixels,
    /// Section heading bottom spacing.
    pub xs: Pixels,
    /// Gap between a check box and its label.
    pub sm: Pixels,
    /// Standard container inset.
    pub md: Pixels,
    /// Section heading top spacing.
    pub lg: Pixels,
    /// Section and group spacing.
    pub xl: Pixels,
    /// Button vertical padding.
    pub button_y: Pixels,
    /// Compact button vertical padding.
    pub compact_button_y: Pixels,
    /// Tab horizontal padding.
    pub tab_x: Pixels,
    /// Tab vertical padding.
    pub tab_y: Pixels,
    /// Check box side length.
    pub checkbox: Pixels,
    /// Tooltip horizontal padding.
    pub tooltip_x: Pixels,
    /// Text field horizontal padding.
    pub input_x: Pixels,
    /// Text field vertical padding.
    pub input_y: Pixels,
    /// Width of a number field step button.
    pub step_button: Pixels,
}
