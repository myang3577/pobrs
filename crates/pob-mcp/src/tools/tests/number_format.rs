//! The number format of answer text, which follows the locale of the user.

use pob_format::NumberLocale;
use rmcp::ServerHandler;

use super::{Fixture, TestResult, no_tables};
use crate::handler::PobMcp;
use crate::tools::NumberFormat;

#[test]
fn answers_with_number_text_state_the_separators_of_the_locale() -> TestResult {
    let locale = NumberLocale::new(",".into(), ".".into(), vec![3], true);
    let fixture = Fixture::with_locale("mcp_number_format", &locale)?;
    fixture.load_poe1_data(no_tables())?;
    let window = fixture.open_window_build()?;
    let expected = NumberFormat {
        decimal: ",".to_owned(),
        grouping: ".".to_owned(),
    };

    let summary = fixture.tools.get_summary(&window)?.data;
    assert_eq!(summary.number_format, expected);
    let breakdown = fixture.tools.get_breakdown(&window, "Life")?.data;
    assert_eq!(breakdown.number_format, expected);
    let summary = serde_json::to_value(fixture.tools.get_summary(&window)?)?;
    assert_eq!(
        summary["number_format"],
        serde_json::json!({"decimal": ",", "grouping": "."})
    );
    Ok(())
}

#[test]
fn the_instructions_state_the_separators_of_the_locale() -> TestResult {
    let fixture = Fixture::new("mcp_number_format_instructions")?;
    let locale = NumberLocale::new(",".into(), ".".into(), vec![3], true);
    let server = PobMcp::new(fixture.sessions.clone(), NumberFormat::from(&locale));
    let instructions = server.get_info().instructions.ok_or("no instructions")?;
    assert!(
        instructions.contains("`,` as the decimal separator and `.` as the grouping separator"),
        "{instructions}"
    );

    let ungrouped = NumberLocale::new(",".into(), ".".into(), Vec::new(), true);
    let instructions = NumberFormat::from(&ungrouped).instructions();
    assert!(
        instructions.contains("`,` as the decimal separator and no grouping separator"),
        "{instructions}"
    );
    Ok(())
}
