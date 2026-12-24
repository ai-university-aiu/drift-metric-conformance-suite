// Import the error helper - Purpose: A store that cannot be opened is unreadable
use crate::error_model::{error_model_unreadable, Outcome};
// Import the store trait and Amazon builder - Purpose: The open source client
use object_store::{aws::AmazonS3Builder, ObjectStore};
// Import the shared pointer - Purpose: Stores are shared
use std::sync::Arc;

// Define a function called platform_amazon_web_services_open_store with a bucket - Purpose: Open a bucket with the standard AWS variables
pub fn platform_amazon_web_services_open_store(bucket: &str) -> Outcome<Arc<dyn ObjectStore>> {
    // Build from the environment - Purpose: The program never handles a secret itself
    AmazonS3Builder::from_env().with_bucket_name(bucket).build().map(|store| Arc::new(store) as Arc<dyn ObjectStore>).map_err(|error| error_model_unreadable(format!("cannot open the Amazon S3 bucket {bucket}: {error}")))
}
