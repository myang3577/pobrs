use gpui::{FontFeatures, FontWeight, Hsla, Pixels, SharedString};

/// Shared colors for surfaces, text, and lines.
#[derive(Clone, Copy, Debug)]
pub struct Colors {
    /// Window background.
    pub background: Hsla,
    /// Background of containers and overlays.
    pub surface: Hsla,
    /// Fill of a control or a highlighted area on a surface.
    pub raised: Hsla,
    /// Main text.
    pub text: Hsla,
    /// Secondary text.
    pub text_muted: Hsla,
    /// Low-emphasis headings.
    pub text_dim: Hsla,
    /// Accent for focus indicators.
    pub accent: Hsla,
    /// Text on an accent fill.
    pub on_accent: Hsla,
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
    /// Fill behind a selected row or option.
    pub selection_fill: Hsla,
    /// Dimmed backdrop behind a modal dialog.
    pub backdrop: Hsla,
}

/// State palettes for the interactive controls.
#[derive(Clone, Copy, Debug)]
pub struct Controls {
    /// Opacity of a disabled control.
    pub disabled_opacity: f32,
    /// Push button.
    pub button: ControlColors,
    /// Push button of the main action of a page or dialog.
    pub primary_button: ControlColors,
    /// Text colors for a destructive button.
    pub danger_text: StateColors,
    /// Check box.
    pub checkbox: ControlColors,
    /// Tab button.
    pub tab: ControlColors,
    /// Text field. `active` of the `border` channel is its focused color.
    pub input: ControlColors,
    /// Multi-line text area.
    pub text_area: ControlColors,
    /// List row.
    pub list_row: ControlColors,
    /// Drop-down trigger field. `active` of the `border` channel is its open color.
    pub select: ControlColors,
    /// Menu item row.
    pub menu: ControlColors,
    /// Scrollbar track (`bg`, `border`) and thumb (`text`).
    pub scrollbar: ControlColors,
    /// Range slider: track (`bg`), outline (`border`), and filled track and knob (`text`).
    /// The `active` color is the knob of a focused slider.
    pub slider: ControlColors,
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

/// Border widths and corner radii.
#[derive(Clone, Copy, Debug)]
pub struct Border {
    /// Standard line width.
    pub width: Pixels,
    /// Corner radius of a control.
    pub radius: Pixels,
    /// Corner radius of a panel or overlay.
    pub panel_radius: Pixels,
    /// Keyboard focus ring width.
    pub focus_width: Pixels,
    /// Selected tab underline and focused field outline width.
    pub selection_width: Pixels,
}

/// Font families, sizes, and weights.
#[derive(Clone, Debug)]
pub struct Text {
    /// Sans-serif family.
    pub family: SharedString,
    /// Family of headings and titles.
    pub heading_family: SharedString,
    /// Monospace family.
    pub mono_family: SharedString,
    /// Family of the game, for the cards that are tooltips in the game.
    pub game_family: SharedString,
    /// Font features of all text. Set them on the root element of a window.
    pub features: FontFeatures,
    /// Body and control text size.
    pub size: Pixels,
    /// Compact toolbar and header control text size.
    pub compact: Pixels,
    /// Tooltip text size.
    pub small: Pixels,
    /// Section heading text size.
    pub section: Pixels,
    /// Panel title text size.
    pub heading: Pixels,
    /// Modal dialog title text size.
    pub title: Pixels,
    /// Toast title text size.
    pub toast_title: Pixels,
    /// Section heading font weight.
    pub section_weight: FontWeight,
    /// Idle tab font weight.
    pub tab_weight: FontWeight,
    /// Selected tab font weight.
    pub tab_selected_weight: FontWeight,
    /// Line height of control text, relative to the font size.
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
    /// Button horizontal padding.
    pub button_x: Pixels,
    /// Button vertical padding.
    pub button_y: Pixels,
    /// Compact button horizontal padding.
    pub compact_button_x: Pixels,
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
    /// Compact text field and select horizontal padding.
    pub compact_input_x: Pixels,
    /// Compact text field and select vertical padding.
    pub compact_input_y: Pixels,
    /// Width of a number field step button.
    pub step_button: Pixels,
    /// Height of the slider track.
    pub slider_track: Pixels,
    /// Size of the slider thumb.
    pub slider_thumb: Pixels,
    /// Scrollbar track thickness.
    pub scrollbar: Pixels,
    /// Minimum length of a scrollbar thumb.
    pub scrollbar_thumb_min: Pixels,
    /// Default height of a list, menu, or select row.
    pub row_height: Pixels,
    /// Default maximum height of a select popover list.
    pub popover_max_height: Pixels,
}
