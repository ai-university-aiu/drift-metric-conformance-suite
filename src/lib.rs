// Publish the error kinds - Purpose: Let callers and tests read failures and exit codes
pub mod error_model;
// Publish the strict JSON reader - Purpose: Refuse repeated keys and null before any field is read
pub mod strict_json_checking;
// Publish the field reader - Purpose: Name the faulty field in every schema message
pub mod field_reader;
// Publish the location parser - Purpose: Understand local, gs, s3 and abfss addresses
pub mod location;
// Publish the storage adapter - Purpose: Give the core one door to stored files
pub mod storage_adapter;
// Publish the convention rules - Purpose: Hold the settings that can change an answer
pub mod convention;
// Publish the reference formulas - Purpose: Hold the arithmetic of the five metrics
pub mod reference_formula;
// Publish the vectors file reader - Purpose: Load and verify the suite
pub mod vector_file;
// Publish the results file reader - Purpose: Load what another tool wrote
pub mod output_file;
// Publish the named difference search - Purpose: Explain a mismatch by another convention
pub mod named_difference;
// Publish the comparison - Purpose: Judge every vector
pub mod comparison;
// Publish the report writer - Purpose: Print reports and vector lists
pub mod report_writer;
// Publish the input emitter - Purpose: Write the inputs for another tool to read
pub mod input_emitter;
// Publish the command line - Purpose: Turn arguments into work and an exit code
pub mod command_line;

// Build the cloud adapter only on request - Purpose: The default build makes no network call
#[cfg(feature = "cloud_storage")]
// Publish the cloud adapter - Purpose: Serve gs, s3 and abfss locations
pub mod cloud_storage;
// Build the Google part only on request - Purpose: Keep the default build free of cloud code
#[cfg(feature = "google_cloud")]
// Publish the Google store opener - Purpose: Serve gs locations
pub mod platform_google_cloud;
// Build the Amazon part only on request - Purpose: Keep the default build free of cloud code
#[cfg(feature = "amazon_web_services")]
// Publish the Amazon store opener - Purpose: Serve s3 locations
pub mod platform_amazon_web_services;
// Build the Azure part only on request - Purpose: Keep the default build free of cloud code
#[cfg(feature = "microsoft_azure")]
// Publish the Azure store opener - Purpose: Serve abfss locations
pub mod platform_microsoft_azure;
