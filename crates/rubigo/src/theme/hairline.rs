use gpui::{FontWeight, Hsla, px, rgb, rgba, transparent_black, white};

use super::{Border, Colors, ControlColors, Controls, Space, StateColors, Text, Theme};

impl Theme {
    /// Create the Hairline 4a preset.
    #[must_use]
    pub fn hairline() -> Self {
        let colors = hairline_colors();
        Self {
            controls: hairline_controls(&colors),
            colors,
            border: Border {
                width: px(1.),
                radius: px(0.),
                focus_width: px(1.),
                selection_width: px(2.),
            },
            text: hairline_text(),
            space: hairline_space(),
        }
    }
}

fn hairline_colors() -> Colors {
    let background = rgb(0x0c_0c_0d).into();
    let text = rgb(0xed_ed_ee).into();
    Colors {
        background,
        surface: background,
        text,
        text_muted: rgb(0x8a_8a_91).into(),
        text_dim: rgb(0x77_77_7f).into(),
        accent: rgb(0xf2_f2_f2).into(),
        accent_line: text,
        hairline: rgb(0x1f_1f_23).into(),
        border_strong: rgb(0x2e_2e_33).into(),
        danger: rgb(0xd9_53_4f).into(),
        text_selection: rgba(0xff_ff_ff_38).into(),
        selection_fill: rgba(0xff_ff_ff_18).into(),
        backdrop: rgba(0x00_00_00_99).into(),
    }
}

fn hairline_controls(colors: &Colors) -> Controls {
    let hover_fill: Hsla = rgba(0xff_ff_ff_0d).into();
    let clear = StateColors::uniform(transparent_black());
    let fill = StateColors {
        hover: hover_fill,
        active: hover_fill,
        ..clear
    };
    let checkbox_line = rgb(0x6a_6a_72).into();
    let control_text: Hsla = rgb(0xbd_bd_c3).into();
    let danger_hover = rgb(0xff_7b_77).into();
    let field_line = rgb(0x3a_3a_40).into();
    let input_border = StateColors {
        hover: colors.text_muted,
        active: colors.text,
        selected: colors.text,
        ..StateColors::uniform(field_line)
    };
    let (list_row, menu, scrollbar) = overlay_control_colors(colors, hover_fill, clear, fill);

    Controls {
        disabled_opacity: 0.5,
        button: ControlColors {
            bg: fill,
            border: clear,
            text: StateColors {
                hover: white(),
                active: white(),
                ..StateColors::uniform(control_text)
            },
        },
        danger_text: StateColors {
            hover: danger_hover,
            active: danger_hover,
            ..StateColors::uniform(colors.danger)
        },
        checkbox: ControlColors {
            bg: StateColors {
                selected: colors.text,
                ..clear
            },
            border: StateColors {
                selected: colors.text,
                ..StateColors::uniform(checkbox_line)
            },
            text: StateColors {
                selected: colors.background,
                ..StateColors::uniform(colors.text)
            },
        },
        tab: ControlColors {
            bg: fill,
            border: StateColors {
                selected: colors.text,
                ..clear
            },
            text: StateColors {
                hover: rgb(0xdd_dd_dd).into(),
                active: rgb(0xdd_dd_dd).into(),
                selected: white(),
                ..StateColors::uniform(colors.text_dim)
            },
        },
        input: ControlColors {
            bg: clear,
            border: input_border,
            text: StateColors::uniform(colors.text),
        },
        text_area: ControlColors {
            bg: StateColors::uniform(colors.surface),
            border: StateColors {
                hover: colors.text_muted,
                active: colors.accent_line,
                selected: colors.accent_line,
                disabled: colors.hairline,
                ..StateColors::uniform(rgb(0x26_26_2a).into())
            },
            text: StateColors::uniform(colors.text),
        },
        select: ControlColors {
            bg: clear,
            border: input_border,
            text: StateColors {
                hover: white(),
                disabled: colors.text_dim,
                ..StateColors::uniform(control_text)
            },
        },
        list_row,
        menu,
        scrollbar,
        slider: slider_colors(colors),
    }
}

fn slider_colors(colors: &Colors) -> ControlColors {
    ControlColors {
        bg: StateColors::uniform(rgb(0x3b_3b_3b).into()),
        border: StateColors::uniform(rgb(0x85_85_85).into()),
        text: StateColors {
            active: colors.accent,
            disabled: colors.text_muted,
            ..StateColors::uniform(colors.accent_line)
        },
    }
}

fn overlay_control_colors(
    colors: &Colors,
    hover_fill: Hsla,
    clear: StateColors,
    fill: StateColors,
) -> (ControlColors, ControlColors, ControlColors) {
    let row_text = StateColors {
        hover: white(),
        active: white(),
        selected: white(),
        disabled: colors.text_dim,
        ..StateColors::uniform(colors.text)
    };
    let selection_bg = StateColors {
        hover: colors.selection_fill,
        active: colors.selection_fill,
        selected: colors.selection_fill,
        ..clear
    };
    let list_row = ControlColors {
        bg: StateColors {
            hover: hover_fill,
            ..selection_bg
        },
        border: clear,
        text: row_text,
    };
    let menu = ControlColors {
        bg: selection_bg,
        border: clear,
        text: row_text,
    };
    let scrollbar = ControlColors {
        bg: fill,
        border: StateColors::uniform(colors.hairline),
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

fn hairline_text() -> Text {
    Text {
        family: "Geist".into(),
        mono_family: "Geist Mono".into(),
        size: px(14.),
        compact: px(13.),
        small: px(12.),
        section: px(11.52),
        title: px(18.),
        toast_title: px(17.6),
        section_weight: FontWeight::MEDIUM,
        tab_weight: FontWeight::MEDIUM,
        tab_selected_weight: FontWeight::SEMIBOLD,
        // Geist ascent plus descent: the CSS `line-height: normal` of the font.
        line_height: 1.3,
    }
}

fn hairline_space() -> Space {
    Space {
        xxs: px(2.),
        xs: px(4.),
        sm: px(6.4),
        md: px(8.),
        lg: px(12.8),
        xl: px(16.),
        button_y: px(4.8),
        compact_button_y: px(2.4),
        tab_x: px(3.2),
        tab_y: px(7.2),
        checkbox: px(14.),
        tooltip_x: px(9.6),
        input_x: px(7.2),
        input_y: px(4.),
        compact_input_x: px(4.8),
        compact_input_y: px(2.4),
        step_button: px(16.),
        slider_track: px(8.),
        slider_thumb: px(15.),
        scrollbar: px(10.),
        scrollbar_thumb_min: px(24.),
        row_height: px(24.),
        popover_max_height: px(280.),
    }
}
