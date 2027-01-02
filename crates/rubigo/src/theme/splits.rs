use std::sync::Arc;

use gpui::{FontFeatures, FontWeight, Hsla, px, rgb, rgba, transparent_black};

use super::{Border, Colors, ControlColors, Controls, Space, StateColors, Text, Theme};

impl Theme {
    /// Create the Splits preset: blue-gray surfaces, filled controls, and soft corners.
    #[must_use]
    pub fn splits() -> Self {
        let colors = splits_colors();
        Self {
            controls: splits_controls(&colors),
            colors,
            border: Border {
                width: px(1.),
                radius: px(6.),
                panel_radius: px(8.),
                focus_width: px(2.),
                selection_width: px(2.),
            },
            text: splits_text(),
            space: splits_space(),
        }
    }
}

fn splits_colors() -> Colors {
    let accent = rgb(0x5a_a2_ff).into();
    Colors {
        background: rgb(0x12_16_1c).into(),
        surface: rgb(0x1a_20_29).into(),
        raised: rgb(0x26_30_40).into(),
        text: rgb(0xe9_ee_f5).into(),
        text_muted: rgb(0xa3_af_bf).into(),
        text_dim: rgb(0x8b_98_aa).into(),
        accent,
        on_accent: rgb(0x08_10_1c).into(),
        accent_line: accent,
        hairline: rgb(0x2a_34_42).into(),
        border_strong: rgb(0x3b_48_5b).into(),
        danger: rgb(0xff_85_76).into(),
        text_selection: rgba(0x5a_a2_ff_55).into(),
        selection_fill: rgba(0x5a_a2_ff_30).into(),
        backdrop: rgba(0x06_08_0c_b0).into(),
    }
}

fn splits_controls(colors: &Colors) -> Controls {
    let hover_fill: Hsla = rgba(0x8f_b4_e8_1c).into();
    let clear = StateColors::uniform(transparent_black());
    let raised_hover = rgb(0x30_3c_4f).into();
    let danger_hover = rgb(0xff_a0_94).into();
    let accent_hover = rgb(0x7b_b5_ff).into();
    let checkbox_line = rgb(0x7a_88_9b).into();
    let field_border = StateColors {
        normal: rgb(0x4a_57_6a).into(),
        hover: colors.text_muted,
        active: colors.accent,
        selected: colors.accent,
        disabled: colors.hairline,
    };
    let field = ControlColors {
        bg: StateColors::uniform(colors.background),
        border: field_border,
        text: StateColors {
            disabled: colors.text_dim,
            ..StateColors::uniform(colors.text)
        },
    };
    let (list_row, menu, scrollbar) = overlay_control_colors(colors, hover_fill, clear);

    Controls {
        disabled_opacity: 0.5,
        button: ControlColors {
            bg: StateColors {
                hover: raised_hover,
                active: colors.border_strong,
                selected: rgb(0x2b_4a_75).into(),
                ..StateColors::uniform(colors.raised)
            },
            border: clear,
            text: StateColors::uniform(colors.text),
        },
        primary_button: ControlColors {
            bg: StateColors {
                hover: accent_hover,
                active: accent_hover,
                ..StateColors::uniform(colors.accent)
            },
            border: clear,
            text: StateColors::uniform(colors.on_accent),
        },
        danger_text: StateColors {
            hover: danger_hover,
            active: danger_hover,
            ..StateColors::uniform(colors.danger)
        },
        checkbox: ControlColors {
            bg: StateColors {
                selected: colors.accent,
                ..StateColors::uniform(colors.background)
            },
            border: StateColors {
                selected: colors.accent,
                ..StateColors::uniform(checkbox_line)
            },
            text: StateColors {
                selected: colors.on_accent,
                ..StateColors::uniform(colors.text)
            },
        },
        tab: ControlColors {
            bg: StateColors {
                hover: hover_fill,
                active: hover_fill,
                ..clear
            },
            border: StateColors {
                selected: colors.accent,
                ..clear
            },
            text: StateColors {
                normal: colors.text_muted,
                disabled: colors.text_dim,
                ..StateColors::uniform(colors.text)
            },
        },
        input: field,
        text_area: field,
        select: field,
        list_row,
        menu,
        scrollbar,
        slider: ControlColors {
            bg: StateColors::uniform(colors.background),
            border: StateColors::uniform(field_border.normal),
            text: StateColors {
                active: accent_hover,
                disabled: colors.text_muted,
                ..StateColors::uniform(colors.accent)
            },
        },
    }
}

fn overlay_control_colors(
    colors: &Colors,
    hover_fill: Hsla,
    clear: StateColors,
) -> (ControlColors, ControlColors, ControlColors) {
    let row_text = StateColors {
        disabled: colors.text_dim,
        ..StateColors::uniform(colors.text)
    };
    let list_row = ControlColors {
        bg: StateColors {
            hover: hover_fill,
            active: colors.selection_fill,
            selected: colors.selection_fill,
            ..clear
        },
        border: clear,
        text: row_text,
    };
    let menu = ControlColors {
        bg: StateColors {
            hover: colors.selection_fill,
            ..list_row.bg
        },
        ..list_row
    };
    let scrollbar = ControlColors {
        bg: clear,
        border: clear,
        text: StateColors {
            normal: colors.border_strong,
            hover: colors.text_dim,
            active: colors.text_muted,
            selected: colors.text_muted,
            disabled: transparent_black(),
        },
    };
    (list_row, menu, scrollbar)
}

fn splits_text() -> Text {
    Text {
        family: "Barlow".into(),
        heading_family: "Barlow Semi Condensed".into(),
        mono_family: "Geist Mono".into(),
        game_family: "Fontin SmallCaps".into(),
        // Digits have one width, so that numbers in a column line up.
        features: FontFeatures(Arc::new(vec![("tnum".to_owned(), 1)])),
        size: px(15.),
        compact: px(14.),
        small: px(13.),
        section: px(15.),
        heading: px(16.),
        title: px(20.),
        toast_title: px(17.),
        section_weight: FontWeight::SEMIBOLD,
        tab_weight: FontWeight::MEDIUM,
        tab_selected_weight: FontWeight::SEMIBOLD,
        line_height: 1.3,
    }
}

fn splits_space() -> Space {
    Space {
        xxs: px(2.),
        xs: px(4.),
        sm: px(6.4),
        md: px(8.),
        lg: px(12.8),
        xl: px(16.),
        button_x: px(12.),
        button_y: px(6.),
        compact_button_x: px(8.),
        compact_button_y: px(3.),
        tab_x: px(8.),
        tab_y: px(7.2),
        checkbox: px(16.),
        tooltip_x: px(9.6),
        input_x: px(10.),
        input_y: px(5.),
        compact_input_x: px(8.),
        compact_input_y: px(3.),
        step_button: px(16.),
        slider_track: px(8.),
        slider_thumb: px(15.),
        scrollbar: px(10.),
        scrollbar_thumb_min: px(24.),
        row_height: px(26.),
        popover_max_height: px(280.),
    }
}
