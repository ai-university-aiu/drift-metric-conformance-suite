// Import the error helper - Purpose: A store that cannot be opened is unreadable
use crate::error_model::{error_model_unreadable, Outcome};
// Import the Google client pieces - Purpose: The open source client
use object_store::{gcp::{GcpCredential, GoogleCloudStorageBuilder}, ClientOptions, ObjectStore, StaticCredentialProvider};
// Import the shared pointer - Purpose: Stores are shared
use std::sync::Arc;

// Define a function called platform_google_cloud_build with a builder and a bucket - Purpose: Finish a store and name the failure
fn platform_google_cloud_build(builder: GoogleCloudStorageBuilder, bucket: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Build the store - Purpose: Report failures with exit code three
    builder.build().map(|store| Arc::new(store) as Arc<dyn ObjectStore>).map_err(|error| error_model_unreadable(format!("cannot open the Google Cloud Storage bucket {bucket}: {error}")))
}

// Define a function called platform_google_cloud_open_emulator_store with a bucket and a host - Purpose: Point at a local look-alike with no real credential, for testing only
pub fn platform_google_cloud_open_emulator_store(bucket: &str, host: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Add a scheme when absent - Purpose: The variable often holds only host and port
    let url = if host.contains("://") { host.to_string() } else { format!("http://{host}") };
    // Hold an empty token - Purpose: The client's upload asks for a token even when signing is skipped, and must never ask a real service
    let empty = Arc::new(StaticCredentialProvider::new(GcpCredential { bearer: String::new() }));
    // Build against the look-alike - Purpose: No real service is contacted
    platform_google_cloud_build(GoogleCloudStorageBuilder::new().with_bucket_name(bucket).with_base_url(&url).with_skip_signature(true).with_credentials(empty).with_client_options(ClientOptions::new().with_allow_http(true)), bucket)
}

// Define a function called platform_google_cloud_open_store with a bucket - Purpose: Open a bucket with standard credentials, or a local emulator when the standard variable names one
pub fn platform_google_cloud_open_store(bucket: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Conditional block: if an emulator host is set, then use it - Purpose: For local testing only
    if let Some(host) = std::env::var("STORAGE_EMULATOR_HOST").ok().filter(|value| !value.trim().is_empty()) {
        // Open the look-alike - Purpose: No credential search happens
        return platform_google_cloud_open_emulator_store(bucket, &host);
    }
    // Read the settings from the environment - Purpose: The program never handles a secret itself
    platform_google_cloud_build(GoogleCloudStorageBuilder::from_env().with_bucket_name(bucket), bucket)
}
