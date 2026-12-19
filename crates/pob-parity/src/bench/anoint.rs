//! Desktop anoint and instill ranking over the recipe-bearing notables of one build.

use pob_build::{BuildState, CancelToken, PowerStat};

use super::summary::{Workload, measure_passes};

pub(super) fn run_anoint(state: &mut BuildState, iterations: usize) -> Result<Workload, String> {
    let stat = PowerStat::CombinedDps;
    let candidates = state
        .anoint_ranking_snapshot(0)
        .and_then(|snapshot| snapshot.candidate_count(None))
        .map_err(|err| err.to_string())?;
    let mut compute = || {
        let batch = state
            .anoint_ranking_snapshot(0)
            .and_then(|snapshot| snapshot.compute_batch(stat, &CancelToken::new()))
            .map_err(|err| err.to_string())?;
        let result = batch
            .result(stat)
            .ok_or_else(|| "missing CombinedDps anoint ranking".to_owned())?;
        if !result.used_recipe_filter {
            return Err("anoint recipes missing; regenerate the exported passive tree".to_owned());
        }
        if candidates == 0 || result.entries.len() != candidates {
            return Err(format!(
                "anoint ranking evaluated {} of {candidates} CombinedDps candidates",
                result.entries.len(),
            ));
        }
        state.store_anoint_ranking(&batch);
        Ok(())
    };
    compute()?;
    measure_passes(candidates, iterations, compute)
}
