// Build these tests only with a cloud feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Include the shared helpers - Purpose: The vectors path
mod common;
// Import the vectors path - Purpose: Real content
use common::VECTORS;
// Import the cloud adapter - Purpose: The unit under test
use drift_metric_conformance_suite::cloud_storage::{CloudStorage, CloudStoreFactory};
// Import the command line - Purpose: Whole commands
use drift_metric_conformance_suite::command_line::command_line_run;
// Import the error types - Purpose: Check kinds
use drift_metric_conformance_suite::error_model::{ErrorKind, Outcome};
// Import the location type - Purpose: The factory receives it
use drift_metric_conformance_suite::location::{location_parse, LocationPlatform, ParsedLocation};
// Import the writer - Purpose: Capture reports
use drift_metric_conformance_suite::report_writer::StreamReportWriter;
// Import the storage trait - Purpose: Call the adapter
use drift_metric_conformance_suite::storage_adapter::StorageAdapter;
// Import the in-memory store - Purpose: A stand-in for a platform
use object_store::{memory::InMemory, ObjectStore};
// Import the shared pointer - Purpose: One store for every call
use std::sync::Arc;

// Define the record called MemoryFactory - Purpose: Always hand out the same memory store
struct MemoryFactory(Arc<InMemory>);

// Implement the factory - Purpose: The seam used by the adapter
impl CloudStoreFactory for MemoryFactory {
    // Define opening - Purpose: The container is ignored
    fn cloud_storage_open_store(&self, _location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> { Ok(self.0.clone()) }
}

// Define the test - Purpose: Every command works against a store
#[test]
// Define a function called test_cloud_round_trip - Purpose: Emit, repeat, conflict and check through the adapter
fn test_cloud_round_trip() {
    // Build the adapter over memory - Purpose: No network
    let storage = CloudStorage::cloud_storage_new(Box::new(MemoryFactory(Arc::new(InMemory::new())))).unwrap();
    // Upload the vectors - Purpose: Through the adapter
    storage.storage_adapter_create_new("s3://b/vectors.json", &std::fs::read(VECTORS).unwrap()).unwrap();
    // Name the runner - Purpose: Short lines
    let run = |arguments: &[&str]| command_line_run(&arguments.iter().map(|text| text.to_string()).collect::<Vec<_>>(), &storage, &mut StreamReportWriter(Vec::new()), &mut Vec::new());
    // Emit twice - Purpose: Idempotent
    assert!((0..2).all(|_| run(&["emit_inputs", "--vectors", "s3://b/vectors.json", "--directory", "gs://b/inputs/"]) == 0));
    // Refuse to replace an object - Purpose: Create only
    assert_eq!(storage.storage_adapter_create_new("s3://b/vectors.json", b"x").unwrap_err().kind, ErrorKind::Unreadable);
    // An absent object is nothing for a look and unreadable for a read - Purpose: Two behaviours
    assert!(storage.storage_adapter_read_if_present("s3://b/none").unwrap().is_none() && run(&["list_vectors", "--vectors", "s3://b/none"]) == 3);
    // A bucket without a file and an oversized object are refused - Purpose: Exit two
    storage.storage_adapter_create_new("s3://b/big.json", &vec![b' '; 10_000_001]).unwrap();
    // Check both - Purpose: Configuration errors
    assert_eq!((run(&["list_vectors", "--vectors", "s3://b"]), run(&["list_vectors", "--vectors", "s3://b/big.json"])), (2, 2));
}

// Define the test - Purpose: Address forms
#[test]
// Define a function called test_location_forms - Purpose: Four platforms and the refusals
fn test_location_forms() {
    // Parse the long Azure form - Purpose: Account and container
    let parsed = location_parse("abfss://box@acct.dfs.core.windows.net/a/b.json").unwrap();
    // Check the parts - Purpose: Exact
    assert_eq!((parsed.platform, parsed.container.as_str(), parsed.account.as_deref(), parsed.path.as_str()), (LocationPlatform::Azure, "box", Some("acct"), "a/b.json"));
    // Refuse bad forms - Purpose: Never guess
    assert!(["", "s3://", "s3://b/../x", "gs://b//x", "ftp://b/x"].iter().all(|text| location_parse(text).is_err()));
}
