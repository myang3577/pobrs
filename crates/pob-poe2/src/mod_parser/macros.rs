//! Macros for the tables of the parser. Each entry names the captures of its pattern `c`.

/// A table of whole lines. An entry gives the modifiers of the line in brackets, or an expression
/// in braces that gives them. A `None` there means that the line is not valid.
macro_rules! special_lines {
    (
        $(#[$doc:meta])*
        $vis:vis static $name:ident |$captures:ident| { $($key:literal => $mods:tt,)* }
    ) => {
        special_lines! {
            $(#[$doc])*
            $vis static $name |$captures, _game| { $($key => $mods,)* }
        }
    };
    (
        $(#[$doc:meta])*
        $vis:vis static $name:ident |$captures:ident, $game:ident| {
            $($key:literal => $mods:tt,)*
        }
    ) => {
        $(#[$doc])*
        $vis static $name: &[(&str, $crate::mod_parser::special::Special)] = &[$((
            $key,
            |$captures, $game| {
                let _ = ($captures, $game);
                special_lines!(@mods $mods)
            },
        ),)*];
    };
    (@mods [$($modifier:tt)*]) => { Some(vec![$($modifier)*]) };
    (@mods $mods:block) => { Option::<Vec<pob_core::mod_db::Mod>>::from($mods) };
}

/// A table of phrases. An entry gives the scope of the phrase.
macro_rules! phrases {
    (
        $(#[$doc:meta])*
        $vis:vis static $name:ident |$captures:ident| { $($key:literal => $scope:expr,)* }
    ) => {
        $(#[$doc])*
        $vis static $name: &[(&str, $crate::mod_parser::tables::Phrase)] = &[$((
            $key,
            |$captures| {
                let _ = $captures;
                $scope
            },
        ),)*];
    };
}
