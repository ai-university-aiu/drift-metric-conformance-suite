// Include the shared helpers - Purpose: The vectors path
mod common;
// Import the vectors path - Purpose: Real bytes for the fake
use common::VECTORS;
// Import the command line - Purpose: The unit under test
use drift_metric_conformance_suite::command_line::command_line_run;
// Import the report type - Purpose: The fake writer receives it
use drift_metric_conformance_suite::comparison::ConformanceReport;
// Import the error helpers - Purpose: Fakes return errors
use drift_metric_conformance_suite::error_model::{error_model_exit_code, error_model_internal, error_model_unreadable, Outcome};
// Import the writer seam - Purpose: Faked
use drift_metric_conformance_suite::report_writer::{ReportFormat, ReportWriter};
// Import the storage seam - Purpose: Faked
use drift_metric_conformance_suite::storage_adapter::StorageAdapter;
// Import the suite type - Purpose: The fake writer receives it
use drift_metric_conformance_suite::vector_file::Suite;
// Import interior mutability - Purpose: Record calls
use std::cell::RefCell;
// Import the map type - Purpose: Fake files
use std::collections::BTreeMap;

// Define the record called FakeStorage - Purpose: Files in memory with a call log
#[derive(Default)]
// Define the fields of FakeStorage - Purpose: Content and history
struct FakeStorage {
    // Hold the files - Purpose: Location to bytes
    files: RefCell<BTreeMap<String, Vec<u8>>>,
    // Hold the calls in order - Purpose: Assert on the conversation
    calls: RefCell<Vec<String>>,
}

// Implement the storage seam - Purpose: Record every call
impl StorageAdapter for FakeStorage {
    // Define reading - Purpose: From memory
    fn storage_adapter_read_bytes(&self, location: &str) -> Outcome<Vec<u8>> {
        // Record the call - Purpose: Order matters
        self.calls.borrow_mut().push(format!("read {location}"));
        // Answer or refuse - Purpose: A missing file is unreadable
        self.files.borrow().get(location).cloned().ok_or_else(|| error_model_unreadable("refused"))
    }

    // Define the optional read - Purpose: From memory
    fn storage_adapter_read_if_present(&self, location: &str) -> Outcome<Option<Vec<u8>>> {
        // Record the call - Purpose: Order matters
        self.calls.borrow_mut().push(format!("look {location}"));
        // Answer - Purpose: Absent is nothing
        Ok(self.files.borrow().get(location).cloned())
    }

    // Define creating - Purpose: Record the write
    fn storage_adapter_create_new(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Record the call - Purpose: Writes are counted
        self.calls.borrow_mut().push(format!("create {location}"));
        // Keep the content - Purpose: As a real store would
        self.files.borrow_mut().insert(location.to_string(), bytes.to_vec());
        // Succeed - Purpose: Always
        Ok(())
    }

    // Define preparing - Purpose: Record it
    fn storage_adapter_prepare_directory(&self, location: &str) -> Outcome<()> {
        // Record the call - Purpose: Order matters
        self.calls.borrow_mut().push(format!("prepare {location}"));
        // Succeed - Purpose: Always
        Ok(())
    }
}

// Define the record called FakeWriter - Purpose: Count what would be printed
#[derive(Default)]
// Define the fields of FakeWriter - Purpose: Received reports and lists
struct FakeWriter {
    // Hold the reports - Purpose: Assert exactly one
    reports: Vec<ConformanceReport>,
    // Hold the number of lists - Purpose: Assert none
    lists: usize,
    // Hold whether to fail - Purpose: A broken output stream
    fails: bool,
}

// Implement the writer seam - Purpose: Record only
impl ReportWriter for FakeWriter {
    // Define the list call - Purpose: Count it
    fn report_writer_write_vector_list(&mut self, _suite: &Suite, _format: ReportFormat) -> Outcome<()> {
        // Count - Purpose: One more
        self.lists += 1;
        // Succeed - Purpose: Always
        Ok(())
    }
    // Define the report call - Purpose: Keep the report
    fn report_writer_write_report(&mut self, report: &ConformanceReport, _format: ReportFormat) -> Outcome<()> {
        // Keep it - Purpose: For assertions
        self.reports.push(report.clone());
        // Fail when asked - Purpose: Exercise the internal fault path
        if self.fails { Err(error_model_internal("broken")) } else { Ok(()) }
    }
}

// Define a function called storage with vectors and results present - Purpose: The usual fake
fn storage() -> FakeStorage {
    // Create the fake - Purpose: Empty
    let fake = FakeStorage::default();
    // Add the real vectors - Purpose: Under a fake name
    fake.files.borrow_mut().insert("v.json".into(), std::fs::read(VECTORS).unwrap());
    // Add an empty results file - Purpose: Header only
    fake.files.borrow_mut().insert("o.csv".into(), b"vector_name,value\n".to_vec());
    // Return it - Purpose: Ready
    fake
}

// Define a function called run with a fake, a writer and arguments - Purpose: Call the unit
fn run(fake: &FakeStorage, writer: &mut FakeWriter, arguments: &[&str]) -> i32 {
    // Own the arguments - Purpose: The library takes strings
    let owned: Vec<String> = arguments.iter().map(|text| text.to_string()).collect();
    // Run it - Purpose: Notes are discarded
    command_line_run(&owned, fake, writer, &mut Vec::new())
}

// Define the test - Purpose: Order of reading
#[test]
// Define a function called test_command_line_reads_vectors_before_output - Purpose: The suite is verified first
fn test_command_line_reads_vectors_before_output() {
    // Run a check - Purpose: With fakes
    let (fake, mut writer) = (storage(), FakeWriter::default());
    // Expect the finding code - Purpose: Nothing is covered
    assert_eq!(run(&fake, &mut writer, &["check", "--vectors", "v.json", "--output", "o.csv"]), 1);
    // Check the conversation - Purpose: Two reads in order and nothing else
    assert_eq!(*fake.calls.borrow(), ["read v.json", "read o.csv"]);
}

// Define the test - Purpose: One report only
#[test]
// Define a function called test_report_writer_receives_one_report - Purpose: And no list
fn test_report_writer_receives_one_report() {
    // Run a check - Purpose: With fakes
    let (fake, mut writer) = (storage(), FakeWriter::default());
    // Run it - Purpose: Ignore the code here
    run(&fake, &mut writer, &["check", "--vectors", "v.json", "--output", "o.csv"]);
    // Count what arrived - Purpose: Exactly one report
    assert_eq!((writer.reports.len(), writer.lists), (1, 0));
}

// Define the test - Purpose: Unreadable input
#[test]
// Define a function called test_unreadable_file_gives_exit_code_three - Purpose: And nothing is printed
fn test_unreadable_file_gives_exit_code_three() {
    // Use an empty fake - Purpose: Every read is refused
    let (fake, mut writer) = (FakeStorage::default(), FakeWriter::default());
    // Expect three - Purpose: The vectors cannot be read
    assert_eq!(run(&fake, &mut writer, &["check", "--vectors", "v.json", "--output", "o.csv"]), 3);
    // Nothing was printed and the results were never asked for - Purpose: Stop at the first fault
    assert_eq!((writer.reports.len(), fake.calls.borrow().len()), (0, 1));
}

// Define the test - Purpose: Internal faults
#[test]
// Define a function called test_internal_fault_gives_exit_code_four - Purpose: The fourth class
fn test_internal_fault_gives_exit_code_four() {
    // Make the writer fail - Purpose: Force the path
    let (fake, mut writer) = (storage(), FakeWriter { fails: true, ..Default::default() });
    // Expect four - Purpose: The published code
    assert_eq!(run(&fake, &mut writer, &["check", "--vectors", "v.json", "--output", "o.csv"]), 4);
    // Check the mapping too - Purpose: Same number
    assert_eq!(error_model_exit_code(error_model_internal("x").kind), 4);
}

// Define the test - Purpose: Check all before writing any
#[test]
// Define a function called test_emit_writes_nothing_when_one_file_conflicts - Purpose: No create call at all
fn test_emit_writes_nothing_when_one_file_conflicts() {
    // Plant a different manifest, which is planned last - Purpose: The conflict is found after 44 looks
    let fake = storage();
    // Add it - Purpose: Different content
    fake.files.borrow_mut().insert("d/inputs_manifest.json".into(), b"other".to_vec());
    // Expect two - Purpose: Refused
    assert_eq!(run(&fake, &mut FakeWriter::default(), &["emit_inputs", "--vectors", "v.json", "--directory", "d/"]), 2);
    // No write happened - Purpose: The point of the test
    assert!(!fake.calls.borrow().iter().any(|call| call.starts_with("create")));
}

// Define the test - Purpose: A second emit writes nothing
#[test]
// Define a function called test_second_emit_creates_nothing - Purpose: Identical files are kept
fn test_second_emit_creates_nothing() {
    // Run twice on one fake - Purpose: The first run fills it
    let fake = storage();
    // Loop block: run twice and clear the log between - Purpose: Look only at the second run
    for _ in 0..2 {
        // Clear the log - Purpose: Fresh record
        fake.calls.borrow_mut().clear();
        // Run - Purpose: Succeeds
        assert_eq!(run(&fake, &mut FakeWriter::default(), &["emit_inputs", "--vectors", "v.json", "--directory", "d"]), 0);
    }
    // The second run created nothing - Purpose: Idempotent
    assert!(!fake.calls.borrow().iter().any(|call| call.starts_with("create")));
}
