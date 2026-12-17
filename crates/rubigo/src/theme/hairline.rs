use gpui::{px, rgb, rgba, transparent_black, white};

use super::{Border, Colors, ControlColors, Controls, Space, StateColors, Text, Theme};

impl Theme {
    /// Create the Hairline 4a preset.
    #[must_use]
    pub fn hairline() -> Self {
        let background = rgb(0x0c_0c_0d).into();
        let text = rgb(0xed_ed_ee).into();
        let text_dim = rgb(0x77_77_7f).into();
        let hover_fill = rgba(0xff_ff_ff_0d).into();
        let clear = StateColors::uniform(transparent_black());
        let fill = StateColors {
            hover: hover_fill,
            active: hover_fill,
            ..clear
        };
        let checkbox_line = rgb(0x6a_6a_72).into();
        let danger = rgb(0xd9_53_4f).into();
        let danger_hover = rgb(0xff_7b_77).into();
        let field_line = rgb(0x3a_3a_40).into();
        let text_muted = rgb(0x8a_8a_91).into();

        Self {
            colors: Colors {
                background,
                surface: background,
                text,
                text_muted,
                text_dim,
                accent: rgb(0xf2_f2_f2).into(),
                accent_line: text,
                hairline: rgb(0x1f_1f_23).into(),
                border_strong: rgb(0x2e_2e_33).into(),
                danger,
                text_selection: rgba(0xff_ff_ff_38).into(),
            },
            controls: Controls {
                disabled_opacity: 0.5,
                button: ControlColors {
                    bg: fill,
                    border: clear,
                    text: StateColors {
                        hover: white(),
                        active: white(),
                        ..StateColors::uniform(rgb(0xbd_bd_c3).into())
                    },
                },
                danger_text: StateColors {
                    hover: danger_hover,
                    active: danger_hover,
                    ..StateColors::uniform(danger)
                },
                checkbox: ControlColors {
                    bg: StateColors {
                        selected: text,
                        ..clear
                    },
                    border: StateColors {
                        selected: text,
                        ..StateColors::uniform(checkbox_line)
                    },
                    text: StateColors {
                        selected: background,
                        ..StateColors::uniform(text)
                    },
                },
                tab: ControlColors {
                    bg: fill,
                    border: StateColors {
                        selected: text,
                        ..clear
                    },
                    text: StateColors {
                        hover: rgb(0xdd_dd_dd).into(),
                        active: rgb(0xdd_dd_dd).into(),
                        selected: white(),
                        ..StateColors::uniform(text_dim)
                    },
                },
                input: ControlColors {
                    bg: clear,
                    border: StateColors {
                        hover: text_muted,
                        active: text,
                        selected: text,
                        ..StateColors::uniform(field_line)
                    },
                    text: StateColors::uniform(text),
                },
            },
            border: Border {
                width: px(1.),
                radius: px(0.),
                focus_width: px(1.),
                selection_width: px(2.),
            },
            text: text_sizes(),
            space: spacing(),
        }
    }
}

fn text_sizes() -> Text {
    Text {
        family: "Geist".into(),
        mono_family: "Geist Mono".into(),
        size: px(14.),
        small: px(12.),
        section: px(11.52),
        // Geist ascent plus descent: the CSS `line-height: normal` of the font.
        line_height: 1.3,
    }
}

fn spacing() -> Space {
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
        step_button: px(16.),
    }
}
