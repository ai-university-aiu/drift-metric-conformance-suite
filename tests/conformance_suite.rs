// Include the shared helpers - Purpose: Run commands
mod common;
// Import the helpers - Purpose: Short names
use common::{folder, run, shipped, VECTORS};
// Import the value type - Purpose: Read documents
use serde_json::Value;

// Define a function called path with a name - Purpose: A file of the repository
fn path(name: &str) -> String { format!("{}/{name}", env!("CARGO_MANIFEST_DIR")) }

// Define a function called read with a name - Purpose: Its text
fn read(name: &str) -> String { std::fs::read_to_string(path(name)).unwrap() }

// Define a function called assert_valid with a schema name and a document - Purpose: The document matches the published schema
fn assert_valid(schema: &str, document: &Value) {
    // Compile the schema - Purpose: From the published file
    let validator = jsonschema::validator_for(&serde_json::from_str(&read(&format!("schemas/{schema}.schema.json"))).unwrap()).unwrap();
    // List the problems - Purpose: A useful failure message
    let problems: Vec<String> = validator.iter_errors(document).map(|error| error.to_string()).collect();
    // Expect none - Purpose: Schema and program agree
    assert!(problems.is_empty(), "{schema}: {problems:?}");
}

// Define the test - Purpose: Published reports stay byte-exact
#[test]
// Define a function called test_recorded_reports_are_byte_exact - Purpose: Same files, same bytes on every machine
fn test_recorded_reports_are_byte_exact() {
    // Loop block: for each recorded case, run and compare - Purpose: Text and JSON
    for (results, format, expected, code) in [("results_all_pass.json", "text", "expected_report_all_pass.txt", 0), ("results_mixed.csv", "text", "expected_report_mixed.txt", 1), ("results_mixed.csv", "json", "expected_report_mixed.json", 1), ("../comparison/scipy_1_18_1.csv", "text", "../comparison/report_scipy_1_18_1.txt", 1), ("../comparison/evidently_0_7_23.csv", "text", "../comparison/report_evidently_0_7_23.txt", 1)] {
        // Run the check - Purpose: On the shipped files
        let done = run(&["check", "--vectors", VECTORS, "--output", &path(&format!("conformance/{results}")), "--format", format]);
        // Compare code and bytes - Purpose: Exact
        assert_eq!((done.code, done.out), (code, read(&format!("conformance/{expected}"))), "{results} {format}");
    }
}

// Define the test - Purpose: Every read and written form matches its schema
#[test]
// Define a function called test_documents_match_the_published_schemas - Purpose: Five schemas, five documents
fn test_documents_match_the_published_schemas() {
    // Check the shipped inputs - Purpose: What the tool reads
    assert_valid("vectors_file", &shipped());
    // Check the example results - Purpose: What another tool writes
    assert_valid("output_file", &serde_json::from_str(&read("conformance/results_all_pass.json")).unwrap());
    // Check the report - Purpose: What the tool prints
    assert_valid("conformance_report", &serde_json::from_str(&read("conformance/expected_report_mixed.json")).unwrap());
    // Check the list - Purpose: list_vectors in JSON
    assert_valid("vector_list", &serde_json::from_str(&run(&["list_vectors", "--vectors", VECTORS, "--format", "json"]).out).unwrap());
    // Emit the inputs - Purpose: The manifest is written to disk
    let target = folder("manifest").to_string_lossy().into_owned();
    // Write them - Purpose: Succeeds
    assert_eq!(run(&["emit_inputs", "--vectors", VECTORS, "--directory", &target]).code, 0);
    // Check the manifest - Purpose: Against its schema
    assert_valid("inputs_manifest", &serde_json::from_str(&std::fs::read_to_string(format!("{target}/inputs_manifest.json")).unwrap()).unwrap());
}

// Define the test - Purpose: The program itself keeps the exit codes
#[test]
// Define a function called test_program_exit_codes - Purpose: Run the built binary
fn test_program_exit_codes() {
    // Name the runner - Purpose: Short lines
    let code = |arguments: &[&str]| std::process::Command::new(env!("CARGO_BIN_EXE_drift_metric_conformance_suite")).args(arguments).output().unwrap().status.code().unwrap();
    // Success, help and version - Purpose: Exit zero
    assert_eq!((code(&["list_vectors", "--vectors", VECTORS]), code(&["help"]), code(&["--version"])), (0, 0, 0));
    // A finding, a mistake and a missing file - Purpose: One, two and three
    assert_eq!((code(&["check", "--vectors", VECTORS, "--output", &path("conformance/results_mixed.csv")]), code(&["nothing"]), code(&["list_vectors", "--vectors", "no_such_file.json"])), (1, 2, 3));
}
