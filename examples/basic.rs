//! Minimal standalone use of bd-process.
use bd_process::{Sort, list};
use bd_search::Query;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let filter = Query::parse("")?;
    let report = list(&filter, Sort::Memory, 5)?;
    println!(
        "{} records examined, {} skipped",
        report.examined, report.skipped
    );
    Ok(())
}
