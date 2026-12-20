//! The order of the leagues in the league drop-downs (`TradeQuery:UpdateRealms` and
//! `CompareBuySimilar` `fetchLeaguesForRealm`).

/// The leagues that last, in the order that the drop-downs show them after the others.
const PERMANENT: [&str; 4] = ["Standard", "Hardcore", "Ruthless", "Hardcore Ruthless"];

/// `leagues` in the order of the drop-downs: the challenge leagues first, the softcore ones
/// before the others, then the permanent leagues.
#[must_use]
pub fn league_choices(leagues: &[String]) -> Vec<String> {
    let is_permanent = |league: &str| PERMANENT.contains(&league);
    let is_softcore = |league: &str| {
        !(league.contains("Hardcore") || league.contains("Ruthless") || league.starts_with("HC "))
    };
    let challenge = leagues.iter().filter(|league| !is_permanent(league));
    let (softcore, other): (Vec<&String>, Vec<&String>) =
        challenge.partition(|league| is_softcore(league));
    let permanent = PERMANENT
        .iter()
        .filter(|league| leagues.iter().any(|known| known == *league))
        .map(|league| (*league).to_owned());
    softcore
        .into_iter()
        .chain(other)
        .cloned()
        .chain(permanent)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::league_choices;

    #[test]
    fn challenge_softcore_leagues_come_first() {
        let leagues: Vec<String> = [
            "Standard",
            "Hardcore",
            "Keepers",
            "Hardcore Keepers",
            "HC Rise of the Abyssal",
            "Ruthless",
            "Private League (PL1)",
        ]
        .map(str::to_owned)
        .to_vec();
        assert_eq!(
            league_choices(&leagues),
            [
                "Keepers",
                "Private League (PL1)",
                "Hardcore Keepers",
                "HC Rise of the Abyssal",
                "Standard",
                "Hardcore",
                "Ruthless",
            ]
        );
    }
}
