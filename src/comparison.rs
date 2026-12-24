// Import the metric table - Purpose: Reports use metric names
use crate::convention::{convention_name, CONVENTION_METRIC_NAMES};
// Import the error helper - Purpose: A bad tolerance is a configuration error
use crate::error_model::{error_model_configuration, Outcome};
// Import the explanation search - Purpose: Failing numbers are explained
use crate::named_difference::named_difference_explain;
// Import the results type - Purpose: What the other tool wrote
use crate::output_file::ToolOutput;
// Import the suite types - Purpose: What was expected
use crate::vector_file::{Suite, TestVector};

// Name the statuses in report order - Purpose: The counts list every one
pub const COMPARISON_STATUSES: [&str; 4] = ["pass", "differs", "differs_by_convention", "not_covered"];

// Derive comparison - Purpose: Tests compare results
#[derive(Debug, Clone, PartialEq)]
// Define the record called VectorResult - Purpose: The judgement of one vector
pub struct VectorResult {
    // Hold the vector name - Purpose: Sort key
    pub vector_name: String,
    // Hold the metric name - Purpose: What was measured
    pub metric_name: &'static str,
    // Hold the status - Purpose: One of the four
    pub status: &'static str,
    // Hold the expected value - Purpose: From the suite
    pub expected_value: f64,
    // Hold the received value - Purpose: Absent when not covered
    pub received_value: Option<f64>,
    // Hold the tolerance used - Purpose: Shown to the reader
    pub tolerance: f64,
    // Hold the reasons - Purpose: Why this status
    pub explanations: Vec<String>,
}

// Derive comparison - Purpose: Tests compare reports
#[derive(Debug, Clone, PartialEq)]
// Define the record called ConformanceReport - Purpose: The whole judgement
pub struct ConformanceReport {
    // Hold the suite name - Purpose: What was run
    pub suite_name: String,
    // Hold the suite version - Purpose: Which release of it
    pub suite_version: String,
    // Hold the tool name - Purpose: not_stated for CSV
    pub tool_name: String,
    // Hold the tool version - Purpose: not_stated for CSV
    pub tool_version: String,
    // Hold the results - Purpose: Sorted by vector name
    pub results: Vec<VectorResult>,
    // Hold the warnings - Purpose: Unknown names in the results
    pub warnings: Vec<String>,
    // Hold the verdict - Purpose: conforms or does_not_conform
    pub verdict: &'static str,
}

// Define a function called comparison_choose_tolerance with a vector, the suite and the option - Purpose: The option wins, then the vector, then the default
pub fn comparison_choose_tolerance(vector: &TestVector, suite: &Suite, option: Option<f64>) -> Outcome<f64> {
    // Pick by the order of preference - Purpose: The published rule
    let tolerance = option.or(vector.tolerance).unwrap_or(suite.default_tolerance);
    // Conditional block: if it is negative or not finite, then refuse - Purpose: No difference could be judged
    if !(tolerance >= 0.0 && tolerance.is_finite()) {
        // Return the refusal - Purpose: State the rule
        return Err(error_model_configuration("a tolerance must be a finite number of zero or more"));
    }
    // Return it - Purpose: Use it for this vector
    Ok(tolerance)
}

// Define a function called comparison_check_vector with a vector, the output and a tolerance - Purpose: Judge one vector
fn comparison_check_vector(vector: &TestVector, output: &ToolOutput, tolerance: f64) -> VectorResult {
    // Find the received result - Purpose: It may be absent
    let received = output.results.get(&vector.vector_name);
    // Decide the status and reasons - Purpose: Silence never counts as success
    let (status, explanations) = match received {
        // Report no result - Purpose: not_covered
        None => ("not_covered", vec!["no_result_for_this_vector".to_string()]),
        // Report infinity or not a number - Purpose: No convention explains it
        Some(found) if !found.value.is_finite() => ("differs", vec!["not_a_finite_number".to_string()]),
        // Pass a close value - Purpose: Inside or on the tolerance
        Some(found) if (found.value - vector.expected_value).abs() <= tolerance => ("pass", vec!["within_tolerance".to_string()]),
        // Explain a failing value - Purpose: Named conventions change the status
        Some(found) => match named_difference_explain(vector, found, tolerance) {
            // Report an unexplained difference - Purpose: Plain differs
            names if names.is_empty() => ("differs", vec!["no_known_convention_matches".to_string()]),
            // Report a named difference - Purpose: differs_by_convention
            names => ("differs_by_convention", names),
        },
    };
    // Return the result - Purpose: With every number shown
    VectorResult { vector_name: vector.vector_name.clone(), metric_name: convention_name(&CONVENTION_METRIC_NAMES, vector.metric_name), status, expected_value: vector.expected_value, received_value: received.map(|found| found.value), tolerance, explanations }
}

// Define a function called comparison_check_suite with the suite, the output and the tolerance option - Purpose: Judge every vector and give the verdict
pub fn comparison_check_suite(suite: &Suite, output: &ToolOutput, option: Option<f64>) -> Outcome<ConformanceReport> {
    // Judge each vector - Purpose: A bad tolerance stops the run
    let mut results = suite.vectors.iter().map(|vector| Ok(comparison_check_vector(vector, output, comparison_choose_tolerance(vector, suite, option)?))).collect::<Outcome<Vec<_>>>()?;
    // Sort by name - Purpose: Stable reports
    results.sort_by(|a, b| a.vector_name.cmp(&b.vector_name));
    // Collect the known names - Purpose: Find misspellings
    let known: std::collections::BTreeSet<&str> = suite.vectors.iter().map(|vector| vector.vector_name.as_str()).collect();
    // Warn about every unknown result - Purpose: A misspelled name must be seen
    let warnings = output.results.keys().filter(|name| !known.contains(name.as_str())).map(|name| format!("the result {name:?} matches no vector")).collect();
    // Decide the verdict - Purpose: Every vector must pass
    let verdict = if results.iter().all(|result| result.status == "pass") { "conforms" } else { "does_not_conform" };
    // Name an unstated header field - Purpose: CSV files state none
    let stated = |value: &Option<String>| value.clone().unwrap_or_else(|| "not_stated".to_string());
    // Return the report - Purpose: Ready to print
    Ok(ConformanceReport { suite_name: suite.suite_name.clone(), suite_version: suite.suite_version.clone(), tool_name: stated(&output.tool_name), tool_version: stated(&output.tool_version), results, warnings, verdict })
}
