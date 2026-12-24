// Import the report types - Purpose: What is printed
use crate::comparison::{ConformanceReport, VectorResult, COMPARISON_STATUSES};
// Import the convention writer - Purpose: The list shows every setting
use crate::convention::{convention_name, convention_to_value, CONVENTION_METRIC_NAMES};
// Import the error helper - Purpose: A failed write is reported
use crate::error_model::{error_model_unreadable, Outcome};
// Import the suite types - Purpose: The list of vectors
use crate::vector_file::Suite;
// Import the value types - Purpose: Build the JSON forms
use serde_json::{json, Value};
// Import the writing trait - Purpose: Print to any stream
use std::io::Write;

// Derive comparison - Purpose: Settings carry the form
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the list called ReportFormat - Purpose: The two printed forms
pub enum ReportFormat {
    // Name text - Purpose: The default
    Text,
    // Name JSON - Purpose: Machine readable
    Json,
}

// Define the trait called ReportWriter - Purpose: The seam where tests record what would be printed
pub trait ReportWriter {
    // Declare writing the vector list - Purpose: For list_vectors
    fn report_writer_write_vector_list(&mut self, suite: &Suite, format: ReportFormat) -> Outcome<()>;
    // Declare writing the report - Purpose: For check
    fn report_writer_write_report(&mut self, report: &ConformanceReport, format: ReportFormat) -> Outcome<()>;
}

// Define the record called StreamReportWriter - Purpose: Print to a stream
pub struct StreamReportWriter<W: Write>(pub W);

// Define a function called report_writer_number with a number - Purpose: Write a number JSON can hold, or its word
fn report_writer_number(number: f64) -> Value {
    // Conditional block: choose by finiteness - Purpose: JSON has no infinity
    if number.is_finite() { json!(number) } else if number.is_nan() { json!("NaN") } else if number > 0.0 { json!("Infinity") } else { json!("-Infinity") }
}

// Define a function called report_writer_difference with a result - Purpose: How far off a finite answer was
fn report_writer_difference(result: &VectorResult) -> Option<f64> {
    // Subtract when a finite value arrived - Purpose: Otherwise there is no difference to show
    result.received_value.filter(|value| value.is_finite()).map(|value| (value - result.expected_value).abs())
}

// Define a function called report_writer_result_value with one result - Purpose: The JSON form of one judgement
fn report_writer_result_value(result: &VectorResult) -> Value {
    // Build the object - Purpose: Absent numbers are null
    json!({"vector_name": result.vector_name, "metric_name": result.metric_name, "status": result.status, "expected_value": result.expected_value, "received_value": result.received_value.map(report_writer_number), "difference": report_writer_difference(result).map(report_writer_number), "tolerance": result.tolerance, "explanations": result.explanations})
}

// Define a function called report_writer_count with a report and a status - Purpose: How many vectors have it
fn report_writer_count(report: &ConformanceReport, status: &str) -> usize {
    // Count the matches - Purpose: Used by both forms
    report.results.iter().filter(|result| result.status == status).count()
}

// Define a function called report_writer_report_value with a report - Purpose: The JSON form of the whole report
pub fn report_writer_report_value(report: &ConformanceReport) -> Value {
    // Count each status - Purpose: Every status is listed, even at zero
    let counts: serde_json::Map<String, Value> = COMPARISON_STATUSES.iter().map(|status| (status.to_string(), json!(report_writer_count(report, status)))).collect();
    // Build the object - Purpose: No time stamps, so the bytes are stable
    json!({"schema_version": "1", "suite_name": report.suite_name, "suite_version": report.suite_version, "tool_name": report.tool_name, "tool_version": report.tool_version, "results": report.results.iter().map(report_writer_result_value).collect::<Vec<_>>(), "counts": counts, "warnings": report.warnings, "verdict": report.verdict})
}

// Define a function called report_writer_report_text with a report - Purpose: One line for each vector, then the totals
pub fn report_writer_report_text(report: &ConformanceReport) -> String {
    // Write the header - Purpose: What was checked against what
    let mut text = format!("suite {} {}\ntool {} {}\n", report.suite_name, report.suite_version, report.tool_name, report.tool_version);
    // Loop block: for each result, write its line - Purpose: Expected, received, difference, tolerance and reason
    for result in &report.results {
        // Show the received value or none - Purpose: not_covered has none
        let received = result.received_value.map_or_else(|| "none".to_string(), |value| value.to_string());
        // Show the difference or none - Purpose: Only finite values have one
        let difference = report_writer_difference(result).map_or_else(|| "none".to_string(), |value| value.to_string());
        // Add the line - Purpose: Every verdict is explained
        text.push_str(&format!("{} {} expected {} received {received} difference {difference} tolerance {} {}\n", result.vector_name, result.status, result.expected_value, result.tolerance, result.explanations.join(",")));
    }
    // Loop block: for each warning, write it - Purpose: Unknown names are visible
    for warning in &report.warnings {
        // Add the line - Purpose: Marked as a warning
        text.push_str(&format!("warning {warning}\n"));
    }
    // Loop block: for each status, write its count - Purpose: A summary at the end
    for status in COMPARISON_STATUSES {
        // Add the line - Purpose: Count of this status
        text.push_str(&format!("count {status} {}\n", report_writer_count(report, status)));
    }
    // Add the verdict - Purpose: The last line
    text.push_str(&format!("verdict {}\n", report.verdict));
    // Return the text - Purpose: Ready to print
    text
}

// Define a function called report_writer_list_value with a suite - Purpose: The JSON form of the vector list
pub fn report_writer_list_value(suite: &Suite) -> Value {
    // Describe each vector - Purpose: Name, metric and settings, with no answers
    let vectors: Vec<Value> = suite.vectors.iter().map(|vector| json!({"vector_name": vector.vector_name, "metric_name": convention_name(&CONVENTION_METRIC_NAMES, vector.metric_name), "convention": convention_to_value(&vector.convention)})).collect();
    // Build the object - Purpose: With the suite header
    json!({"schema_version": "1", "suite_name": suite.suite_name, "suite_version": suite.suite_version, "vectors": vectors})
}

// Define a function called report_writer_list_text with a suite - Purpose: One line for each vector
pub fn report_writer_list_text(suite: &Suite) -> String {
    // Write each line - Purpose: Name, metric, then every setting
    suite.vectors.iter().map(|vector| {
        // Read the settings in file form - Purpose: field=value pairs in a fixed order
        let value = convention_to_value(&vector.convention);
        // Join the pairs - Purpose: Names without quotes
        let settings = value.as_object().into_iter().flatten().map(|(name, entry)| format!("{name}={}", entry.as_str().map_or_else(|| entry.as_f64().unwrap_or_default().to_string(), str::to_string))).collect::<Vec<_>>().join(" ");
        // Build the line - Purpose: One vector
        format!("{} {} {settings}\n", vector.vector_name, convention_name(&CONVENTION_METRIC_NAMES, vector.metric_name))
    // Close the closure and gather the parts - Purpose: Give one result
    }).collect()
}

// Implement the stream writer - Purpose: The real printing
impl<W: Write> StreamReportWriter<W> {
    // Define a function called report_writer_emit with text - Purpose: Write and flush, reporting failure
    fn report_writer_emit(&mut self, text: String) -> Outcome<()> {
        // Write then flush - Purpose: A closed pipe or full disk is not silent
        self.0.write_all(text.as_bytes()).and_then(|()| self.0.flush()).map_err(|error| error_model_unreadable(format!("cannot write the output: {error}")))
    }
}

// Implement the trait for the stream writer - Purpose: Choose the form
impl<W: Write> ReportWriter for StreamReportWriter<W> {
    // Define a function called report_writer_write_vector_list - Purpose: Print the list
    fn report_writer_write_vector_list(&mut self, suite: &Suite, format: ReportFormat) -> Outcome<()> {
        // Render and print - Purpose: Text or JSON
        self.report_writer_emit(match format { ReportFormat::Text => report_writer_list_text(suite), ReportFormat::Json => format!("{:#}\n", report_writer_list_value(suite)) })
    }

    // Define a function called report_writer_write_report - Purpose: Print the report
    fn report_writer_write_report(&mut self, report: &ConformanceReport, format: ReportFormat) -> Outcome<()> {
        // Render and print - Purpose: Text or JSON
        self.report_writer_emit(match format { ReportFormat::Text => report_writer_report_text(report), ReportFormat::Json => format!("{:#}\n", report_writer_report_value(report)) })
    }
}
