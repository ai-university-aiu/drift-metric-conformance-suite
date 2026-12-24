// Import the convention writer - Purpose: The manifest states every setting
use crate::convention::{convention_name, convention_to_value, CONVENTION_METRIC_NAMES};
// Import the error helpers - Purpose: A conflict is a configuration error
use crate::error_model::{error_model_configuration, error_model_internal, Outcome};
// Import the input kinds - Purpose: Two file shapes
use crate::reference_formula::VectorInputs;
// Import the storage trait - Purpose: Write through the one door
use crate::storage_adapter::StorageAdapter;
// Import the suite type - Purpose: What to write
use crate::vector_file::{Suite, TestVector};
// Import the value types - Purpose: Build the manifest
use serde_json::{json, Value};

// Name the manifest file - Purpose: One per directory
pub const INPUT_EMITTER_MANIFEST: &str = "inputs_manifest.json";

// Define a function called input_emitter_table with a header and rows - Purpose: Write one CSV file with correct quoting
fn input_emitter_table(header: &[&str], rows: Vec<Vec<String>>) -> Outcome<Vec<u8>> {
    // Create the writer - Purpose: Into memory
    let mut writer = csv::Writer::from_writer(Vec::new());
    // Loop block: for the header and each row, write a record - Purpose: Header first
    for record in std::iter::once(header.iter().map(|text| text.to_string()).collect()).chain(rows) {
        // Write the record - Purpose: Writing to memory should not fail
        writer.write_record(&record).map_err(|error| error_model_internal(error.to_string()))?;
    }
    // Return the bytes - Purpose: The finished file
    writer.into_inner().map_err(|error| error_model_internal(error.to_string()))
}

// Define a function called input_emitter_side with inputs and a side - Purpose: The file of the reference side or the current side
fn input_emitter_side(inputs: &VectorInputs, current: bool) -> Outcome<Vec<u8>> {
    // Choose by kind - Purpose: Categories with counts, or one sample per line
    match inputs {
        // Write categories and counts - Purpose: Histogram form
        VectorInputs::HistogramCounts { category_names, reference_counts, current_counts } => {
            // Pick the side - Purpose: One list of counts
            let counts = if current { current_counts } else { reference_counts };
            // Write the table - Purpose: One row for each category
            input_emitter_table(&["category_name", "count"], category_names.iter().zip(counts).map(|(name, count)| vec![name.clone(), count.to_string()]).collect())
        }
        // Write samples - Purpose: Samples form
        VectorInputs::Samples { reference_samples, current_samples, .. } => {
            // Pick the side - Purpose: One list of samples
            let samples = if current { current_samples } else { reference_samples };
            // Write the table - Purpose: One row for each sample
            input_emitter_table(&["value"], samples.iter().map(|sample| vec![sample.to_string()]).collect())
        }
    }
}

// Define a function called input_emitter_entry with a vector and its two file names - Purpose: Describe one vector without its answer
fn input_emitter_entry(vector: &TestVector, reference_file: &str, current_file: &str) -> Value {
    // Describe the vector - Purpose: Name, metric, settings and files only
    let mut entry = json!({"vector_name": vector.vector_name, "metric_name": convention_name(&CONVENTION_METRIC_NAMES, vector.metric_name), "input_kind": "histogram_counts", "convention": convention_to_value(&vector.convention), "reference_file": reference_file, "current_file": current_file});
    // Conditional block: if the inputs are samples, then add the edges - Purpose: The other tool needs them to bin
    if let VectorInputs::Samples { bin_edges, .. } = &vector.inputs {
        // Mark the kind - Purpose: Samples
        entry["input_kind"] = Value::from("samples");
        // Add the edges - Purpose: The bins
        entry["bin_edges"] = json!(bin_edges);
    }
    // Return the entry - Purpose: For the manifest
    entry
}

// Define a function called input_emitter_plan with the suite - Purpose: List every file name and content, with no expected values
pub fn input_emitter_plan(suite: &Suite) -> Outcome<Vec<(String, Vec<u8>)>> {
    // Start the file list and manifest entries - Purpose: Filled vector by vector
    let (mut files, mut entries) = (Vec::new(), Vec::new());
    // Loop block: for each vector, plan two files and one entry - Purpose: In suite order
    for vector in &suite.vectors {
        // Name both files - Purpose: Vector names are safe file names
        let (reference_file, current_file) = (format!("{}.reference.csv", vector.vector_name), format!("{}.current.csv", vector.vector_name));
        // Keep the entry - Purpose: For the manifest
        entries.push(input_emitter_entry(vector, &reference_file, &current_file));
        // Plan the reference file - Purpose: One side
        files.push((reference_file, input_emitter_side(&vector.inputs, false)?));
        // Plan the current file - Purpose: The other side
        files.push((current_file, input_emitter_side(&vector.inputs, true)?));
    }
    // Build the manifest - Purpose: With the suite header
    let manifest = json!({"schema_version": "1", "suite_name": suite.suite_name, "suite_version": suite.suite_version, "vectors": entries});
    // Plan the manifest - Purpose: Written last
    files.push((INPUT_EMITTER_MANIFEST.to_string(), format!("{manifest:#}\n").into_bytes()));
    // Return the plan - Purpose: Nothing is written yet
    Ok(files)
}

// Define a function called input_emitter_emit with the suite, storage and a directory - Purpose: Write the inputs only when no existing file differs
pub fn input_emitter_emit(suite: &Suite, storage: &dyn StorageAdapter, directory: &str) -> Outcome<usize> {
    // Conditional block: if no directory is named, then refuse - Purpose: An empty name would mean the filesystem root
    if directory.is_empty() {
        // Return the refusal - Purpose: A configuration error
        return Err(error_model_configuration("--directory must not be empty"));
    }
    // Plan every file - Purpose: Know all contents first
    let files = input_emitter_plan(suite)?;
    // Prepare the directory - Purpose: It may not exist
    storage.storage_adapter_prepare_directory(directory)?;
    // Create the list of missing files - Purpose: Only these are written
    let mut missing = Vec::new();
    // Loop block: for each planned file, compare with what exists - Purpose: Refuse before writing anything
    for (name, bytes) in &files {
        // Build the full location - Purpose: Inside the named directory
        let location = format!("{}/{name}", directory.trim_end_matches('/'));
        // Choose by what is there - Purpose: Absent, identical or different
        match storage.storage_adapter_read_if_present(&location)? {
            // Plan to write an absent file - Purpose: Nothing is replaced
            None => missing.push((location, bytes)),
            // Refuse a different file - Purpose: Never destroy the user's content
            Some(found) if &found != bytes => return Err(error_model_configuration(format!("{location} already exists with different content"))),
            // Keep an identical file - Purpose: A second run succeeds
            Some(_) => {}
        }
    }
    // Loop block: for each missing file, create it - Purpose: Exclusive creation
    for (location, bytes) in missing {
        // Create the file - Purpose: Fail if it appeared meanwhile
        storage.storage_adapter_create_new(&location, bytes)?;
    }
    // Return the number of files - Purpose: For the confirmation line
    Ok(files.len())
}
