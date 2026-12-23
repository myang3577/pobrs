//! The jewel radii of the passive tree. The client table `PassiveJewelRadii` gives each size its
//! name, the `Radius` of a full disc, and the `RingInner` and `RingOuter` of a ring, in tree units
//! before `PassiveTreeJewelDistanceMultiplier`. `data-src/<game>/jewel_radii.toml` gives the sizes
//! that jewels have as a disc and the preview colors.

use std::path::Path;

use pob_core::Game;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::extract::cli::replace_json_table;
use crate::extract::tables::{
    col_int, col_key, col_key_list, col_str, open_pinned_install, read_table,
};
use crate::game_data::JewelRadiusDef;
use crate::rule_tables::{game_dir, lua_number as lua_json_number, read_toml};

/// A row of `PassiveJewelRadii`, in tree units before the distance multiplier.
#[derive(Debug, Clone, PartialEq)]
struct ClientRadius {
    /// The display name of the size, such as `Very Large`.
    size: String,
    radius: f64,
    ring_inner: f64,
    ring_outer: f64,
}

/// A size and the color of its preview.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SizeColor {
    size: String,
    /// `#rrggbb`.
    color: String,
}

/// The discs of upgraded jewels. The value of the client passive stat `stat` gives their percent
/// of increased radius.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Increased {
    stat: String,
    discs: Vec<SizeColor>,
}

/// `jewel_radii.toml`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    /// The sizes that jewels have as a full disc, in export order.
    discs: Vec<SizeColor>,
    /// The ring color of every client size.
    rings: Vec<SizeColor>,
    increased: Option<Increased>,
}

/// The display name column of `PassiveJewelRadii`.
const fn name_column(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "Name",
        Game::Poe2 => "DisplayName",
    }
}

fn client_radii(
    install: &crate::assets::game_files::OpenInstall,
) -> Result<(Vec<ClientRadius>, f64), String> {
    let table = |name| read_table(&install.files, &install.schema, install.game, name);
    let radii = table("PassiveJewelRadii")?;
    let strings = table("ClientStrings")?;
    let constants = table("GameConstants")?;
    let rows = radii
        .rows()
        .map(|row| {
            let key = col_key(row, name_column(install.game))?
                .ok_or_else(|| format!("PassiveJewelRadii row {} has no name", row.index()))?;
            let name = strings
                .row(key)
                .ok_or_else(|| format!("PassiveJewelRadii names missing ClientStrings {key}"))?;
            Ok(ClientRadius {
                size: col_str(name, "Text")?,
                radius: f64::from(col_int(row, "Radius")?),
                ring_inner: f64::from(col_int(row, "RingInner")?),
                ring_outer: f64::from(col_int(row, "RingOuter")?),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let multiplier = constants
        .rows()
        .find(|row| col_str(*row, "Id").is_ok_and(|id| id == "PassiveTreeJewelDistanceMultiplier"))
        .ok_or_else(|| "GameConstants has no PassiveTreeJewelDistanceMultiplier".to_owned())
        .and_then(|row| {
            let value = f64::from(col_int(row, "Value")?) / f64::from(col_int(row, "Divisor")?);
            Ok(crate::extract::lua_number(value))
        })?;
    Ok((rows, multiplier))
}

fn check_color(color: &str) -> Result<(), String> {
    let valid = color.strip_prefix('#').is_some_and(|hex| {
        hex.len() == 6
            && hex
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    });
    if valid {
        Ok(())
    } else {
        Err(format!("invalid jewel radius color '{color}'"))
    }
}

/// A distance in tree units as Lua writes it, so that the radii match upstream's numbers.
fn scaled(value: f64, multiplier: f64) -> f64 {
    crate::extract::lua_number(value * multiplier)
}

/// The value of the passive stat `stat` in the client table `PassiveSkills`. Exactly one passive
/// must have it.
fn client_passive_stat(
    install: &crate::assets::game_files::OpenInstall,
    stat: &str,
) -> Result<u32, String> {
    let table = |name| read_table(&install.files, &install.schema, install.game, name);
    let passives = table("PassiveSkills")?;
    let stats = table("Stats")?;
    let mut values = Vec::new();
    for row in passives.rows() {
        for (index, key) in col_key_list(row, "Stats")?.into_iter().enumerate() {
            let id = stats
                .row(key)
                .ok_or_else(|| format!("PassiveSkills stats missing Stats {key}"))
                .and_then(|stat_row| col_str(stat_row, "Id"))?;
            if id == stat {
                values.push(col_int(row, &format!("Stat{}", index + 1))?);
            }
        }
    }
    match values.as_slice() {
        [value] => u32::try_from(*value).map_err(|_| format!("{stat} is negative")),
        _ => Err(format!("{} passives have {stat}, not one", values.len())),
    }
}

/// The jewel radii: the discs of `rules`, a ring per client size in client order, then the
/// increased discs, `increase` percent larger.
fn build(
    client: &[ClientRadius],
    rules: &Rules,
    (multiplier, increase): (f64, Option<u32>),
) -> Result<Vec<JewelRadiusDef>, String> {
    let find = |size: &str| {
        client
            .iter()
            .find(|radius| radius.size == size)
            .ok_or_else(|| format!("PassiveJewelRadii has no size '{size}'"))
    };
    let disc = |rule: &SizeColor, label: String, increased_percent: Option<u32>| {
        check_color(&rule.color)?;
        let scale = f64::from(100 + increased_percent.unwrap_or(0)) / 100.0;
        Ok::<_, String>(JewelRadiusDef {
            label,
            size: rule.size.clone(),
            inner: 0.0,
            outer: scaled(find(&rule.size)?.radius * scale, multiplier),
            color: rule.color.clone(),
            increased_percent,
        })
    };
    let mut radii = rules
        .discs
        .iter()
        .map(|rule| disc(rule, rule.size.clone(), None))
        .collect::<Result<Vec<_>, String>>()?;
    if let Some(unknown) = rules
        .rings
        .iter()
        .find(|rule| !client.iter().any(|radius| radius.size == rule.size))
    {
        return Err(format!("PassiveJewelRadii has no size '{}'", unknown.size));
    }
    for radius in client {
        let rule = rules
            .rings
            .iter()
            .find(|rule| rule.size == radius.size)
            .ok_or_else(|| format!("jewel_radii.toml has no ring color of '{}'", radius.size))?;
        check_color(&rule.color)?;
        radii.push(JewelRadiusDef {
            label: "Variable".to_owned(),
            size: radius.size.clone(),
            inner: scaled(radius.ring_inner, multiplier),
            outer: scaled(radius.ring_outer, multiplier),
            color: rule.color.clone(),
            increased_percent: None,
        });
    }
    if let Some(increased) = &rules.increased {
        let percent = increase.ok_or_else(|| format!("no value of {}", increased.stat))?;
        for rule in &increased.discs {
            radii.push(disc(
                rule,
                format!("Increased {}", rule.size),
                Some(percent),
            )?);
        }
    }
    Ok(radii)
}

/// `merge-jewel-radii`: writes `jewel_radii` of the client at the pinned build into the bundle.
fn merge_jewel_radii(
    game: Game,
    [pins, install, data_src, bundle]: [&Path; 4],
) -> Result<Value, String> {
    let (install, _, _) = open_pinned_install(game, pins, install)?;
    let (client, multiplier) = client_radii(&install)?;
    let rules: Rules = read_toml(&game_dir(data_src, game).join("jewel_radii.toml"))?;
    let increase = (rules.increased.as_ref())
        .map(|increased| client_passive_stat(&install, &increased.stat))
        .transpose()?;
    let radii = build(&client, &rules, (multiplier, increase))?;
    // Integral distances as integers, as the other exported tables write them.
    let encoded = radii
        .iter()
        .map(|radius| {
            let mut value = serde_json::to_value(radius)
                .map_err(|err| format!("failed to encode jewel radius: {err}"))?;
            value["inner"] = lua_json_number(radius.inner)?;
            value["outer"] = lua_json_number(radius.outer)?;
            Ok(value)
        })
        .collect::<Result<Vec<_>, String>>()?;
    replace_json_table(bundle, "jewel_radii", &encoded)?;
    Ok(json!({ "game": game, "jewel_radii": radii.len() }))
}

/// Dispatches `merge-jewel-radii`. Returns `None` for other commands.
pub(in crate::extract) fn dispatch_jewel_radii_cli(
    args: &[String],
) -> Option<Result<(Value, Option<String>), String>> {
    match args {
        [cmd, game, pins, install, data_src, bundle] if cmd == "merge-jewel-radii" => {
            Some(crate::extract::cli::parse_game(game).and_then(|game| {
                let paths = [pins, install, data_src, bundle].map(|path| Path::new(path.as_str()));
                merge_jewel_radii(game, paths).map(|value| (value, None))
            }))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client() -> Vec<ClientRadius> {
        [("Small", 800, 800, 1100), ("Very Large", 2000, 1700, 2000)]
            .into_iter()
            .map(|(size, radius, inner, outer)| ClientRadius {
                size: size.to_owned(),
                radius: f64::from(radius),
                ring_inner: f64::from(inner),
                ring_outer: f64::from(outer),
            })
            .collect()
    }

    fn rules(text: &str) -> Result<Rules, toml::de::Error> {
        toml::from_str(text)
    }

    const RULES: &str = r##"
        discs = [{ size = "Very Large", color = "#c100ff" }]
        rings = [
          { size = "Very Large", color = "#2222cc" },
          { size = "Small", color = "#d35400" },
        ]
        increased = { stat = "ascendancy_non_unique_jewel_radius_+%", discs = [{ size = "Small", color = "#bb6600" }] }
    "##;

    #[test]
    fn radii_scale_the_client_rows() -> Result<(), Box<dyn std::error::Error>> {
        let radii = build(&client(), &rules(RULES)?, (1.2, Some(40)))?;
        let summary: Vec<_> = radii
            .iter()
            .map(|r| {
                (
                    r.label.as_str(),
                    r.size.as_str(),
                    r.inner,
                    r.outer,
                    r.increased_percent,
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                ("Very Large", "Very Large", 0.0, 2400.0, None),
                ("Variable", "Small", 960.0, 1320.0, None),
                ("Variable", "Very Large", 2040.0, 2400.0, None),
                ("Increased Small", "Small", 0.0, 1344.0, Some(40)),
            ]
        );
        // The client passive value gives the increase.
        let larger = build(&client(), &rules(RULES)?, (1.2, Some(50)))?;
        assert_eq!(
            larger.last().map(|r| (r.outer, r.increased_percent)),
            Some((1440.0, Some(50)))
        );
        assert!(build(&client(), &rules(RULES)?, (1.2, None)).is_err());
        // A client change moves the radius.
        let mut moved = client();
        moved[1].radius = 2100.0;
        assert_eq!(
            build(&moved, &rules(RULES)?, (1.2, Some(40)))?[0].outer,
            2520.0
        );
        Ok(())
    }

    #[test]
    fn every_size_needs_a_client_row_and_a_ring_color() -> Result<(), Box<dyn std::error::Error>> {
        let unknown_disc = RULES.replace(
            r#"discs = [{ size = "Very Large""#,
            r#"discs = [{ size = "Huge""#,
        );
        let error = build(&client(), &rules(&unknown_disc)?, (1.2, Some(40)))
            .err()
            .unwrap_or_default();
        assert!(error.contains("no size 'Huge'"), "{error}");
        let mut new_row = client();
        new_row.push(ClientRadius {
            size: "Massive".to_owned(),
            radius: 2400.0,
            ring_inner: 2000.0,
            ring_outer: 2400.0,
        });
        let error = build(&new_row, &rules(RULES)?, (1.2, Some(40)))
            .err()
            .unwrap_or_default();
        assert!(error.contains("no ring color of 'Massive'"), "{error}");
        let bad_color = RULES.replace("#c100ff", "^xC100FF");
        assert!(build(&client(), &rules(&bad_color)?, (1.2, Some(40))).is_err());
        Ok(())
    }
}
