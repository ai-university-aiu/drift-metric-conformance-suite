// Import the error helpers - Purpose: Classify every cloud failure
use crate::error_model::{error_model_configuration, error_model_unreadable, Outcome};
// Import the location parser - Purpose: Split addresses into parts
use crate::location::{location_parse, LocationPlatform, ParsedLocation};
// Import the local adapter and trait - Purpose: Local paths behave exactly as in the default build
use crate::storage_adapter::{storage_adapter_check_size, LocalStorage, StorageAdapter};
// Import the store pieces - Purpose: One open source interface for the three clouds
use object_store::{path::Path as ObjectPath, ObjectStore, ObjectStoreExt, PutMode};
// Import the shared pointer - Purpose: Stores are shared
use std::sync::Arc;

// Define the trait called CloudStoreFactory - Purpose: The seam where tests replace a real platform
pub trait CloudStoreFactory {
    // Declare opening a store - Purpose: Turn a cloud address into a store for its container
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>>;
}

// Define the record called EnvironmentStoreFactory - Purpose: Use each platform's standard environment credentials
pub struct EnvironmentStoreFactory;

// Implement the real factory - Purpose: Open the platform that the address names
impl CloudStoreFactory for EnvironmentStoreFactory {
    // Define a function called cloud_storage_open_store - Purpose: Dispatch to the built platform part
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Choose by platform - Purpose: Each part exists only when its feature is built
        match location.platform {
            // Build with the Google feature - Purpose: Leave the arm out otherwise
            #[cfg(feature = "google_cloud")]
            // Open a Google store - Purpose: gs addresses
            LocationPlatform::Google => crate::platform_google_cloud::platform_google_cloud_open_store(&location.container),
            // Build with the Amazon feature - Purpose: Leave the arm out otherwise
            #[cfg(feature = "amazon_web_services")]
            // Open an Amazon store - Purpose: s3 addresses
            LocationPlatform::Amazon => crate::platform_amazon_web_services::platform_amazon_web_services_open_store(&location.container),
            // Build with the Azure feature - Purpose: Leave the arm out otherwise
            #[cfg(feature = "microsoft_azure")]
            // Open an Azure store - Purpose: abfss addresses
            LocationPlatform::Azure => crate::platform_microsoft_azure::platform_microsoft_azure_open_store(&location.container, location.account.as_deref()),
            // Allow the arm below to be unreachable - Purpose: With every feature built only the local case remains
            #[allow(unreachable_patterns)]
            // Refuse a platform that is not built - Purpose: Say how to build it
            _ => Err(error_model_unreadable("this program was built without the feature for that cloud platform")),
        }
    }
}

// Define the record called CloudStorage - Purpose: One adapter for every address form
pub struct CloudStorage {
    // Hold the factory - Purpose: Real or fake stores
    factory: Box<dyn CloudStoreFactory>,
    // Hold the runtime - Purpose: The store library is asynchronous
    runtime: tokio::runtime::Runtime,
}

// Define the record called CloudObject - Purpose: A store and the key inside it
struct CloudObject {
    // Hold the store - Purpose: Talk to the platform
    store: Arc<dyn ObjectStore>,
    // Hold the key - Purpose: Name the object
    key: ObjectPath,
}

// Define the construction and lookup operations - Purpose: Share the setup between the trait methods
impl CloudStorage {
    // Define a function called cloud_storage_new with a factory - Purpose: Build the adapter once
    pub fn cloud_storage_new(factory: Box<dyn CloudStoreFactory>) -> Outcome<CloudStorage> {
        // Build a single-threaded runtime - Purpose: One request at a time is enough
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|error| error_model_unreadable(format!("cannot start the network runtime: {error}")))?;
        // Return the adapter - Purpose: Ready for use
        Ok(CloudStorage { factory, runtime })
    }

    // Define a function called cloud_storage_object with a location - Purpose: Return nothing for a local path, else the store and key
    fn cloud_storage_object(&self, location: &str) -> Outcome<Option<CloudObject>> {
        // Parse the address - Purpose: Learn its platform
        let parsed = location_parse(location)?;
        // Conditional block: if the path is local, then there is no object - Purpose: The local adapter serves it
        if parsed.platform == LocationPlatform::Local {
            // Return nothing - Purpose: Signal the local case
            return Ok(None);
        }
        // Conditional block: if no object key is given, then refuse - Purpose: A bucket alone is not a file
        if parsed.path.is_empty() {
            // Return the refusal - Purpose: Name the location
            return Err(error_model_configuration(format!("{location} names no file inside its container")));
        }
        // Parse the key - Purpose: Refuse characters the store cannot hold
        let key = ObjectPath::parse(&parsed.path).map_err(|error| error_model_configuration(format!("bad object name in {location}: {error}")))?;
        // Open the store and return both - Purpose: One object is now addressable
        Ok(Some(CloudObject { store: self.factory.cloud_storage_open_store(&parsed)?, key }))
    }

    // Define a function called cloud_storage_fetch with an object and a location - Purpose: Read an object after checking its size
    fn cloud_storage_fetch(&self, object: &CloudObject, location: &str) -> Outcome<Option<Vec<u8>>> {
        // Name the failure message - Purpose: Say which object could not be read
        let fail = |error: object_store::Error| error_model_unreadable(format!("cannot read {location}: {error}"));
        // Run the request - Purpose: Ask for the object
        self.runtime.block_on(async {
            // Choose by the answer - Purpose: Absence is not a failure here
            let answer = match object.store.get(&object.key).await {
                // Keep the answer - Purpose: Its size is known before the bytes
                Ok(found) => found,
                // Report absence - Purpose: The caller decides what it means
                Err(object_store::Error::NotFound { .. }) => return Ok(None),
                // Report other failures - Purpose: Exit code three
                Err(error) => return Err(fail(error)),
            };
            // Check the announced size - Purpose: Refuse a huge object before downloading it
            storage_adapter_check_size(answer.meta.size, location)?;
            // Download the bytes - Purpose: Return them to the core
            answer.bytes().await.map(|bytes| Some(bytes.to_vec())).map_err(fail)
        })
    }
}

// Implement the adapter for every address form - Purpose: The core does not change between platforms
impl StorageAdapter for CloudStorage {
    // Define a function called storage_adapter_read_bytes - Purpose: Read a local file or a cloud object
    fn storage_adapter_read_bytes(&self, location: &str) -> Outcome<Vec<u8>> {
        // Choose by the address - Purpose: Local paths keep their behaviour
        match self.cloud_storage_object(location)? {
            // Read locally - Purpose: Same as the default build
            None => LocalStorage.storage_adapter_read_bytes(location),
            // Read the object - Purpose: An absent object is unreadable
            Some(object) => self.cloud_storage_fetch(&object, location)?.ok_or_else(|| error_model_unreadable(format!("cannot read {location}: not found"))),
        }
    }

    // Define a function called storage_adapter_read_if_present - Purpose: Read what may not exist
    fn storage_adapter_read_if_present(&self, location: &str) -> Outcome<Option<Vec<u8>>> {
        // Choose by the address - Purpose: Local paths keep their behaviour
        match self.cloud_storage_object(location)? {
            // Look locally - Purpose: Same as the default build
            None => LocalStorage.storage_adapter_read_if_present(location),
            // Look in the store - Purpose: Absence comes back as nothing
            Some(object) => self.cloud_storage_fetch(&object, location),
        }
    }

    // Define a function called storage_adapter_create_new - Purpose: Write without replacing
    fn storage_adapter_create_new(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Choose by the address - Purpose: Local paths keep their behaviour
        let Some(object) = self.cloud_storage_object(location)? else {
            // Write locally - Purpose: Same as the default build
            return LocalStorage.storage_adapter_create_new(location, bytes);
        };
        // Put only if absent - Purpose: The platform refuses to overwrite
        let result = self.runtime.block_on(object.store.put_opts(&object.key, bytes.to_vec().into(), PutMode::Create.into()));
        // Map the answer - Purpose: A failed write is exit code three
        result.map(|_| ()).map_err(|error| error_model_unreadable(format!("cannot write {location}: {error}")))
    }

    // Define a function called storage_adapter_prepare_directory - Purpose: Only local paths have directories
    fn storage_adapter_prepare_directory(&self, location: &str) -> Outcome<()> {
        // Conditional block: if the path is local, then create the directory - Purpose: Cloud stores need nothing
        if location_parse(location)?.platform == LocationPlatform::Local {
            // Create it locally - Purpose: Same as the default build
            LocalStorage.storage_adapter_prepare_directory(location)?;
        }
        // Return success - Purpose: The place is ready
        Ok(())
    }
}
