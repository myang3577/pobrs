//! The names of the builds of the Compare tab.

use crate::BuildView;

/// The text between an account name and a build name (`GetShortBuildName`).
const ACCOUNT_SEPARATOR: &str = " - ";

/// The name of a build without a leading `"AccountName - "`, as upstream `GetShortBuildName`.
fn short_build_name(name: &str) -> &str {
    name.split_once(ACCOUNT_SEPARATOR)
        .map_or(name, |(_, short)| short)
}

/// The name of the active build: its saved file name, or `Your Build` for an unsaved build.
#[must_use]
pub fn primary_label(build: &BuildView) -> String {
    let Some(name) = build.session.active_build_name.as_deref() else {
        return "Your Build".to_owned();
    };
    let file = name.rsplit('/').next().unwrap_or(name);
    short_build_name(file.strip_suffix(".xml").unwrap_or(file)).to_owned()
}

#[cfg(test)]
mod tests {
    use super::{primary_label, short_build_name};
    use crate::tests::loaded_state;

    #[test]
    fn the_active_build_is_named_by_its_file_without_the_account()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut build = loaded_state()?.build_view()?.ok_or("no build view")?;
        assert_eq!(primary_label(&build), "Your Build");
        build.session.active_build_name = Some("Leagues/MyAccount - Cleave Slayer".to_owned());
        assert_eq!(primary_label(&build), "Cleave Slayer");
        Ok(())
    }

    #[test]
    fn a_short_build_name_drops_the_account_name() {
        assert_eq!(short_build_name("Account - Cyclone"), "Cyclone");
        assert_eq!(short_build_name("Cyclone"), "Cyclone");
        assert_eq!(short_build_name("A - B - C"), "B - C");
    }
}
