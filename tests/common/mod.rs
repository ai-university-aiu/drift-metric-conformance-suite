// Allow unused helpers - Purpose: Each test file uses only some of them
#![allow(dead_code)]
// Import the command line - Purpose: Run whole commands in process
use drift_metric_conformance_suite::command_line::command_line_run;
// Import the writer - Purpose: Capture printed reports
use drift_metric_conformance_suite::report_writer::StreamReportWriter;
// Import the local adapter - Purpose: Real files
use drift_metric_conformance_suite::storage_adapter::LocalStorage;
// Import the path types - Purpose: Temporary folders
use std::path::PathBuf;

// Define the record called Finished - Purpose: What one command did
pub struct Finished {
    // Hold the exit code - Purpose: The published result
    pub code: i32,
    // Hold standard output - Purpose: Reports
    pub out: String,
    // Hold the note stream - Purpose: Messages
    pub notes: String,
}

// Define a function called run with arguments - Purpose: Run a command against local files and capture both streams
pub fn run(arguments: &[&str]) -> Finished {
    // Own the arguments - Purpose: The library takes strings
    let owned: Vec<String> = arguments.iter().map(|text| text.to_string()).collect();
    // Create the writer and notes - Purpose: Capture in memory
    let (mut writer, mut notes) = (StreamReportWriter(Vec::new()), Vec::new());
    // Run the command - Purpose: The same call as the program
    let code = command_line_run(&owned, &LocalStorage, &mut writer, &mut notes);
    // Return what happened - Purpose: Tests assert on it
    Finished { code, out: String::from_utf8(writer.0).unwrap(), notes: String::from_utf8(notes).unwrap() }
}

// Define a function called folder with a name - Purpose: Give each test its own empty folder
pub fn folder(name: &str) -> PathBuf {
    // Build a unique path - Purpose: Tests run in parallel
    let path = std::env::temp_dir().join(format!("drift_metric_conformance_suite_{}_{name}", std::process::id()));
    // Remove any old content - Purpose: Start clean
    let _ = std::fs::remove_dir_all(&path);
    // Create it - Purpose: Ready for files
    std::fs::create_dir_all(&path).unwrap();
    // Return the path - Purpose: Used by the test
    path
}

// Define a function called write with a folder, a name and content - Purpose: Put one file in place and give its location
pub fn write(folder: &std::path::Path, name: &str, content: impl AsRef<[u8]>) -> String {
    // Build the path - Purpose: Inside the test folder
    let path = folder.join(name);
    // Write the content - Purpose: The fixture
    std::fs::write(&path, content).unwrap();
    // Return the location text - Purpose: Commands take text
    path.to_string_lossy().into_owned()
}

// Name the shipped vectors - Purpose: Most tests use them
pub const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/conformance/vectors.json");

// Define a function called shipped - Purpose: The shipped vectors as an editable value
pub fn shipped() -> serde_json::Value {
    // Read and parse - Purpose: Tests plant faults in a copy
    serde_json::from_str(&std::fs::read_to_string(VECTORS).unwrap()).unwrap()
}
