//! Themed Lucide icons. `assets/icons` has the bundled SVG files and their license.

use gpui::{App, Hsla, IntoElement, Pixels, Window, prelude::*, svg};

use crate::Theme;

macro_rules! icons {
    ($($variant:ident => $file:literal,)+) => {
        /// A bundled Lucide icon. [`IconName::Check`] is the check mark of a toggle menu item.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum IconName {
            $(#[doc = concat!("The Lucide `", $file, "` icon.")] $variant,)+
        }

        impl IconName {
            /// Every bundled icon, in alphabetical order of the Lucide names.
            pub const ALL: &[Self] = &[$(Self::$variant,)+];

            /// The Lucide name of the icon.
            #[must_use]
            pub const fn lucide_name(self) -> &'static str {
                match self {
                    $(Self::$variant => $file,)+
                }
            }

            /// The SVG source of the icon.
            #[must_use]
            pub const fn svg(self) -> &'static [u8] {
                match self {
                    $(Self::$variant => include_bytes!(concat!("../assets/icons/", $file, ".svg")),)+
                }
            }
        }
    };
}

icons! {
    Activity => "activity",
    AppWindow => "app-window",
    ArrowLeft => "arrow-left",
    BatteryCharging => "battery-charging",
    BicepsFlexed => "biceps-flexed",
    Bomb => "bomb",
    BookOpen => "book-open",
    Bot => "bot",
    Brain => "brain",
    Brush => "brush",
    Calculator => "calculator",
    Check => "check",
    ChevronDown => "chevron-down",
    ChevronLeft => "chevron-left",
    ChevronRight => "chevron-right",
    ChevronUp => "chevron-up",
    CircleCheck => "circle-check",
    CircleMinus => "circle-minus",
    CirclePlus => "circle-plus",
    ClipboardPaste => "clipboard-paste",
    Coins => "coins",
    Command => "command",
    Compass => "compass",
    Copy => "copy",
    CopyPlus => "copy-plus",
    Crosshair => "crosshair",
    Crown => "crown",
    Download => "download",
    Droplet => "droplet",
    Droplets => "droplets",
    ExternalLink => "external-link",
    Eye => "eye",
    EyeOff => "eye-off",
    Feather => "feather",
    File => "file",
    FilePlus => "file-plus",
    Flame => "flame",
    FlaskConical => "flask-conical",
    FolderOpen => "folder-open",
    FolderPlus => "folder-plus",
    FolderSearch => "folder-search",
    Footprints => "footprints",
    Gauge => "gauge",
    Gem => "gem",
    Ghost => "ghost",
    GitCompare => "git-compare",
    GitCompareArrows => "git-compare-arrows",
    Hammer => "hammer",
    Heart => "heart",
    History => "history",
    Hourglass => "hourglass",
    Import => "import",
    Info => "info",
    Layers => "layers",
    LayoutDashboard => "layout-dashboard",
    Link => "link",
    ListTree => "list-tree",
    Lock => "lock",
    LockOpen => "lock-open",
    Map => "map",
    Maximize2 => "maximize-2",
    Megaphone => "megaphone",
    Minus => "minus",
    PackagePlus => "package-plus",
    PanelLeftClose => "panel-left-close",
    PanelLeftOpen => "panel-left-open",
    PanelRightClose => "panel-right-close",
    PanelRightOpen => "panel-right-open",
    PanelsTopLeft => "panels-top-left",
    Pencil => "pencil",
    PersonStanding => "person-standing",
    PictureInPicture2 => "picture-in-picture-2",
    Pin => "pin",
    Plus => "plus",
    Redo2 => "redo-2",
    RotateCcw => "rotate-ccw",
    Ruler => "ruler",
    Save => "save",
    Scissors => "scissors",
    Search => "search",
    Settings2 => "settings-2",
    Share2 => "share-2",
    Shield => "shield",
    ShieldAlert => "shield-alert",
    ShieldHalf => "shield-half",
    Shirt => "shirt",
    ShoppingCart => "shopping-cart",
    Skull => "skull",
    SlidersHorizontal => "sliders-horizontal",
    Snowflake => "snowflake",
    Sparkles => "sparkles",
    SquarePen => "square-pen",
    Star => "star",
    StickyNote => "sticky-note",
    Sword => "sword",
    Swords => "swords",
    Target => "target",
    TextSelect => "text-select",
    Trash2 => "trash-2",
    TrendingDown => "trending-down",
    TrendingUp => "trending-up",
    TriangleAlert => "triangle-alert",
    Undo2 => "undo-2",
    Users => "users",
    WandSparkles => "wand-sparkles",
    Waypoints => "waypoints",
    Wind => "wind",
    X => "x",
    Zap => "zap",
}

/// A Lucide icon drawn in one color. The default size is the body text size, and the default
/// color is the body text color of the theme.
#[derive(IntoElement)]
#[must_use]
pub struct Icon {
    name: IconName,
    size: Option<Pixels>,
    color: Option<Hsla>,
}

impl Icon {
    /// Create an icon of `name`.
    pub const fn new(name: IconName) -> Self {
        Self {
            name,
            size: None,
            color: None,
        }
    }

    /// Set the width and height of the icon.
    pub const fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }

    /// Set the stroke color of the icon.
    pub const fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let size = self.size.unwrap_or(theme.text.size);
        svg()
            .data(self.name.svg())
            .size(size)
            .flex_none()
            .text_color(self.color.unwrap_or(theme.colors.text))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use gpui::{Context, IntoElement, Render, TestAppContext, Window, div, prelude::*, px};

    use super::{Icon, IconName};
    use crate::Theme;

    #[test]
    fn every_svg_file_is_a_bundled_icon_and_every_icon_has_its_file() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icons");
        let files: BTreeSet<String> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                name.strip_suffix(".svg").map(str::to_owned)
            })
            .collect();
        let names: BTreeSet<String> = IconName::ALL
            .iter()
            .map(|icon| icon.lucide_name().to_owned())
            .collect();
        assert_eq!(files, names);
        assert_eq!(names.len(), IconName::ALL.len(), "the names are unique");
        assert!(dir.join("LICENSE").is_file(), "the Lucide license ships");
    }

    #[test]
    fn every_icon_is_a_lucide_stroke_svg() {
        for icon in IconName::ALL {
            let svg = String::from_utf8_lossy(icon.svg());
            let class = format!("lucide-{}", icon.lucide_name());
            assert!(svg.contains(&class), "{icon:?} is the {class} file");
            assert!(svg.contains("stroke=\"currentColor\""), "{icon:?}");
        }
    }

    struct Icons;

    impl Render for Icons {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let accent = Theme::get(cx).colors.accent;
            div()
                .flex()
                .children(IconName::ALL.iter().map(|&name| Icon::new(name)))
                .child(Icon::new(IconName::Check).size(px(24.)).color(accent))
        }
    }

    #[gpui::test]
    fn every_icon_draws(cx: &mut TestAppContext) {
        assert!(cx.update(crate::init).is_ok());
        let (_, cx) = cx.add_window_view(|_, _| Icons);
        assert!(cx.refresh().is_ok());
    }
}
