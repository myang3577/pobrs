//! Discarding orphaned unmodelled data on a build with many values.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use pob_core::build_xml::BuildDocument;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const COUNT: u32 = 100_000;

/// A quadratic search needs minutes for this build. A linear one needs milliseconds, also in a
/// debug build.
const LIMIT: Duration = Duration::from_secs(20);

#[test]
fn discard_orphaned_data_of_many_values_is_linear() -> TestResult {
    let mut inputs = String::new();
    let mut ranges = String::new();
    for index in 0..COUNT {
        write!(inputs, r#"<Input name="{index}" number="1" z=""/>"#)?;
        write!(ranges, r#"<ModRange id="{index}" range="0.5" z=""/>"#)?;
    }
    let mut doc = BuildDocument::parse(&format!(
        r#"<PathOfBuilding2><Build level="1"/>
        <Items><Item id="1">Text{ranges}</Item></Items>
        <Config><ConfigSet id="1">{inputs}</ConfigSet></Config></PathOfBuilding2>"#
    ))?;
    assert_eq!(doc.config_sets[0].unmodelled.parts.len(), COUNT as usize);
    assert_eq!(doc.items[0].unmodelled.parts.len(), COUNT as usize);

    let start = Instant::now();
    doc.discard_orphaned_unmodelled();
    assert_eq!(doc.config_sets[0].unmodelled.parts.len(), COUNT as usize);
    assert_eq!(doc.items[0].unmodelled.parts.len(), COUNT as usize);

    doc.config_sets[0].inputs.truncate(1);
    doc.items[0].mod_ranges.truncate(1);
    doc.discard_orphaned_unmodelled();
    assert!(
        start.elapsed() < LIMIT,
        "discard took {:?}",
        start.elapsed()
    );
    assert_eq!(
        doc.config_sets[0]
            .unmodelled
            .parts
            .keys()
            .collect::<Vec<_>>(),
        ["Input 0"]
    );
    assert_eq!(
        doc.items[0].unmodelled.parts.keys().collect::<Vec<_>>(),
        ["ModRange 0"]
    );
    Ok(())
}
