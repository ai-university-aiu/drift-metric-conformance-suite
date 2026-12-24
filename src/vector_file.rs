// Import the convention reader - Purpose: Each vector states its settings
use crate::convention::{convention_lookup, convention_read, Convention, MetricName, CONVENTION_METRIC_NAMES};
// Import the error helpers - Purpose: Faults here are schema errors
use crate::error_model::{error_model_configuration, Outcome};
// Import the field reader - Purpose: Name the faulty field
use crate::field_reader::{field_reader_clean_text, field_reader_open, FieldReader};
// Import the formulas - Purpose: Recompute every expected value
use crate::reference_formula::{reference_formula_compute, Route, VectorInputs};
// Import the storage trait - Purpose: Read the file through the one door
use crate::storage_adapter::StorageAdapter;
// Import the strict parser - Purpose: Refuse repeated keys
use crate::strict_json_checking::strict_json_checking_parse;
// Import the value type - Purpose: Walk the document
use serde_json::Value;
// Import the set type - Purpose: Find repeated names
use std::collections::BTreeSet;

// Name the largest number of bins - Purpose: The published limit
pub const VECTOR_FILE_BIN_LIMIT: usize = 100_000;
// Name the largest count - Purpose: Larger counts lose whole-number precision
pub const VECTOR_FILE_COUNT_LIMIT: f64 = 1e15;
// Name the agreement the file and the two routes must reach - Purpose: One trillionth
const VECTOR_FILE_AGREEMENT: f64 = 1e-12;

// Derive printing - Purpose: Tests show vectors
#[derive(Debug, Clone)]
// Define the record called TestVector - Purpose: One fixed case
pub struct TestVector {
    // Hold the name - Purpose: Results refer to it
    pub vector_name: String,
    // Hold the metric - Purpose: What is measured
    pub metric_name: MetricName,
    // Hold the inputs - Purpose: Counts or samples
    pub inputs: VectorInputs,
    // Hold the settings - Purpose: Everything that changes the answer
    pub convention: Convention,
    // Hold the answer - Purpose: Verified on load
    pub expected_value: f64,
    // Hold the own tolerance - Purpose: Overrides the default
    pub tolerance: Option<f64>,
}

// Derive printing - Purpose: Tests show suites
#[derive(Debug, Clone)]
// Define the record called Suite - Purpose: One loaded vectors file
pub struct Suite {
    // Hold the suite name - Purpose: Shown in reports
    pub suite_name: String,
    // Hold the suite version - Purpose: Shown in reports
    pub suite_version: String,
    // Hold the default tolerance - Purpose: Used when nothing else is given
    pub default_tolerance: f64,
    // Hold the vectors - Purpose: In file order
    pub vectors: Vec<TestVector>,
}

// Define a function called vector_file_check_name with a name - Purpose: Allow only safe characters, so a name can become a file name
fn vector_file_check_name(name: &str) -> bool {
    // Test the first character and the rest - Purpose: Lowercase letters, digits and underscores, at most 128
    name.len() <= 128 && name.starts_with(|c: char| c.is_ascii_lowercase()) && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

// Define a function called vector_file_read_counts with a reader, a name and a length - Purpose: Read one list of counts
fn vector_file_read_counts(fields: &mut FieldReader, name: &str, length: usize) -> Outcome<Vec<f64>> {
    // Read the numbers - Purpose: A list is required
    let counts = fields.field_reader_numbers(name)?;
    // Conditional block: if the length or a count is wrong, then refuse - Purpose: One non-negative count for each category
    if counts.len() != length || counts.iter().any(|&count| !(0.0..=VECTOR_FILE_COUNT_LIMIT).contains(&count)) {
        // Return the refusal - Purpose: State the rule
        return Err(fields.field_reader_fault(name, "must hold one count from 0 to 1e15 for each category"));
    }
    // Return the counts - Purpose: They are valid
    Ok(counts)
}

// Define a function called vector_file_read_histogram with a reader - Purpose: Read named categories and their counts
fn vector_file_read_histogram(fields: &mut FieldReader) -> Outcome<VectorInputs> {
    // Read the names - Purpose: One for each bin
    let items = fields.field_reader_list("category_names")?;
    // Conditional block: if there are no bins or too many, then refuse - Purpose: The published limit
    if items.is_empty() || items.len() > VECTOR_FILE_BIN_LIMIT {
        // Return the refusal - Purpose: State the limit
        return Err(fields.field_reader_fault("category_names", "must hold from 1 to 100000 names"));
    }
    // Name the path - Purpose: For messages about one name
    let path = fields.field_reader_path("category_names");
    // Check each name - Purpose: Text without control characters
    let category_names = items.into_iter().map(|item| field_reader_clean_text(item, &path)).collect::<Outcome<Vec<_>>>()?;
    // Conditional block: if a name repeats, then refuse - Purpose: Two bins cannot share a name
    if category_names.iter().collect::<BTreeSet<_>>().len() != category_names.len() {
        // Return the refusal - Purpose: State the rule
        return Err(fields.field_reader_fault("category_names", "must not repeat a name"));
    }
    // Read the reference counts - Purpose: Same length as the names
    let reference_counts = vector_file_read_counts(fields, "reference_counts", category_names.len())?;
    // Read the current counts - Purpose: Same length as the names
    let current_counts = vector_file_read_counts(fields, "current_counts", category_names.len())?;
    // Return the inputs - Purpose: Histogram form
    Ok(VectorInputs::HistogramCounts { category_names, reference_counts, current_counts })
}

// Define a function called vector_file_read_samples with a reader - Purpose: Read two sorted sample lists and the bin edges
fn vector_file_read_samples(fields: &mut FieldReader) -> Outcome<VectorInputs> {
    // Read the reference samples - Purpose: A list of numbers
    let reference_samples = fields.field_reader_numbers("reference_samples")?;
    // Read the current samples - Purpose: A list of numbers
    let current_samples = fields.field_reader_numbers("current_samples")?;
    // Read the edges - Purpose: They define the bins
    let bin_edges = fields.field_reader_numbers("bin_edges")?;
    // Conditional block: if a sample list is unsorted, then refuse - Purpose: The published form is sorted
    if !reference_samples.is_sorted() || !current_samples.is_sorted() {
        // Return the refusal - Purpose: State the rule
        return Err(fields.field_reader_fault("reference_samples", "and current_samples must be sorted from smallest to largest"));
    }
    // Conditional block: if the edges are too few, too many or not increasing, then refuse - Purpose: Bins must be well formed
    if bin_edges.len() < 2 || bin_edges.len() > VECTOR_FILE_BIN_LIMIT + 1 || bin_edges.windows(2).any(|pair| pair[0] >= pair[1]) {
        // Return the refusal - Purpose: State the rule
        return Err(fields.field_reader_fault("bin_edges", "must hold from 2 to 100001 strictly increasing numbers"));
    }
    // Return the inputs - Purpose: Samples form
    Ok(VectorInputs::Samples { reference_samples, current_samples, bin_edges })
}

// Define a function called vector_file_read_vector with a value and a place - Purpose: Read one vector
fn vector_file_read_vector(value: Value, place: &str) -> Outcome<TestVector> {
    // Open the object - Purpose: Read it field by field
    let mut fields = field_reader_open(value, place)?;
    // Read the name - Purpose: Required
    let vector_name = fields.field_reader_text("vector_name")?;
    // Conditional block: if the name has unsafe characters, then refuse - Purpose: It becomes a file name
    if !vector_file_check_name(&vector_name) {
        // Return the refusal - Purpose: State the rule
        return Err(fields.field_reader_fault("vector_name", "must start with a lowercase letter and hold only lowercase letters, digits and underscores, at most 128"));
    }
    // Read the metric name - Purpose: Required
    let metric_text = fields.field_reader_text("metric_name")?;
    // Look the metric up - Purpose: Refuse unknown metrics
    let metric_name = convention_lookup(&CONVENTION_METRIC_NAMES, &metric_text).ok_or_else(|| fields.field_reader_fault("metric_name", "is not a metric of this version"))?;
    // Read the inputs by their kind - Purpose: Histogram counts or samples
    let inputs = match fields.field_reader_text("input_kind")?.as_str() {
        // Read counts - Purpose: Histogram form
        "histogram_counts" => vector_file_read_histogram(&mut fields)?,
        // Read samples - Purpose: Samples form
        "samples" => vector_file_read_samples(&mut fields)?,
        // Refuse other kinds - Purpose: State the two kinds
        _ => return Err(fields.field_reader_fault("input_kind", "must be histogram_counts or samples")),
    };
    // Read the convention block - Purpose: Required
    let block = fields.field_reader_required("convention")?;
    // Validate the settings - Purpose: They depend on the metric and the input kind
    let convention = convention_read(block, &fields.field_reader_path("convention"), metric_name, matches!(inputs, VectorInputs::Samples { .. }))?;
    // Read the answer - Purpose: Required
    let expected_value = fields.field_reader_number("expected_value")?;
    // Read the own tolerance - Purpose: Optional
    let tolerance = fields.field_reader_optional("tolerance").map(|item| item.as_f64().filter(|number| *number >= 0.0).ok_or_else(|| fields.field_reader_fault("tolerance", "must be a number of zero or more"))).transpose()?;
    // Refuse unknown fields - Purpose: A misspelling must not be ignored
    fields.field_reader_finish()?;
    // Return the vector - Purpose: Its form is valid
    Ok(TestVector { vector_name, metric_name, inputs, convention, expected_value, tolerance })
}

// Define a function called vector_file_verify with a vector - Purpose: Refuse a vector whose stated answer either route disputes
fn vector_file_verify(vector: &TestVector) -> Outcome<()> {
    // Name the refusal - Purpose: Every message names the vector
    let refuse = |why: String| error_model_configuration(format!("vector {}: {why}", vector.vector_name));
    // Loop block: for each route, compare with the stated answer - Purpose: Two independent checks
    for route in [Route::First, Route::Second] {
        // Compute the value - Purpose: Binning errors surface here
        let computed = reference_formula_compute(&vector.inputs, vector.metric_name, &vector.convention, route).map_err(refuse)?;
        // Conditional block: if the answer is not finite, then refuse - Purpose: This version has no infinite answers
        if !computed.is_finite() {
            // Return the refusal - Purpose: Say why
            return Err(refuse("the true answer is infinite or undefined".to_string()));
        }
        // Square both sides of a second route distance - Purpose: A square root magnifies rounding near zero, so the divergences are compared
        let (mine, stated) = if route == Route::Second && vector.metric_name == MetricName::JensenShannonDistance { (computed * computed, vector.expected_value * vector.expected_value.abs()) } else { (computed, vector.expected_value) };
        // Conditional block: if the stated answer disagrees, then refuse - Purpose: A typing error must not accuse a correct tool
        if (mine - stated).abs() > VECTOR_FILE_AGREEMENT {
            // Return the refusal - Purpose: Show both numbers
            return Err(refuse(format!("expected_value {} disagrees with the computed value {computed}", vector.expected_value)));
        }
    }
    // Return success - Purpose: Both routes agree
    Ok(())
}

// Define a function called vector_file_parse with the bytes - Purpose: Read and verify a whole vectors file
pub fn vector_file_parse(bytes: &[u8]) -> Outcome<Suite> {
    // Parse the document - Purpose: Repeated keys and null are refused
    let mut fields = field_reader_open(strict_json_checking_parse(bytes, "the vectors file")?, "vectors_file")?;
    // Conditional block: if the schema version is unknown, then refuse - Purpose: Never guess a newer format
    if fields.field_reader_text("schema_version")? != "1" {
        // Return the refusal - Purpose: State the supported version
        return Err(fields.field_reader_fault("schema_version", "must be \"1\""));
    }
    // Read the suite name - Purpose: Required
    let suite_name = fields.field_reader_text("suite_name")?;
    // Read the suite version - Purpose: Required
    let suite_version = fields.field_reader_text("suite_version")?;
    // Read the default tolerance - Purpose: Required
    let default_tolerance = fields.field_reader_number("default_tolerance")?;
    // Conditional block: if the tolerance is negative, then refuse - Purpose: A difference is never negative
    if default_tolerance < 0.0 {
        // Return the refusal - Purpose: State the rule
        return Err(fields.field_reader_fault("default_tolerance", "must be zero or more"));
    }
    // Read the list - Purpose: Required
    let items = fields.field_reader_list("vectors")?;
    // Conditional block: if the list is empty, then refuse - Purpose: Checking nothing must not count as success
    if items.is_empty() {
        // Return the refusal - Purpose: State the rule
        return Err(fields.field_reader_fault("vectors", "must hold at least one vector"));
    }
    // Refuse unknown fields - Purpose: A misspelling must not be ignored
    fields.field_reader_finish()?;
    // Create the name set and list - Purpose: Names must be unique
    let (mut names, mut vectors) = (BTreeSet::new(), Vec::new());
    // Loop block: for each item, read, check the name and verify - Purpose: Every answer is recomputed
    for (index, item) in items.into_iter().enumerate() {
        // Read the vector - Purpose: Schema checks
        let vector = vector_file_read_vector(item, &format!("vectors[{index}]"))?;
        // Conditional block: if the name repeats, then refuse - Purpose: Results must match one vector
        if !names.insert(vector.vector_name.clone()) {
            // Return the refusal - Purpose: Name the repeat
            return Err(error_model_configuration(format!("vector name {} appears twice", vector.vector_name)));
        }
        // Verify the answer - Purpose: Two routes
        vector_file_verify(&vector)?;
        // Keep the vector - Purpose: It passed
        vectors.push(vector);
    }
    // Return the suite - Purpose: Everything is verified
    Ok(Suite { suite_name, suite_version, default_tolerance, vectors })
}

// Define a function called vector_file_load with storage and a location - Purpose: Read the file and parse it
pub fn vector_file_load(storage: &dyn StorageAdapter, location: &str) -> Outcome<Suite> {
    // Read then parse - Purpose: One step for the command line
    vector_file_parse(&storage.storage_adapter_read_bytes(location)?)
}
