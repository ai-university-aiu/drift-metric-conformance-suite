// Import the error helpers - Purpose: Classify every storage failure
use crate::error_model::{error_model_configuration, error_model_unreadable, Outcome};
// Import the location parser - Purpose: Refuse cloud addresses in the local adapter
use crate::location::{location_parse, LocationPlatform};
// Import the reading and writing traits - Purpose: Read with a limit and write new files
use std::io::{ErrorKind, Read, Write};

// Name the largest accepted file - Purpose: The published size limit
pub const STORAGE_ADAPTER_SIZE_LIMIT: u64 = 10_000_000;

// Define the trait called StorageAdapter - Purpose: The only door through which the core touches stored files
pub trait StorageAdapter {
    // Declare reading a file - Purpose: Fetch a whole file no larger than the limit
    fn storage_adapter_read_bytes(&self, location: &str) -> Outcome<Vec<u8>>;
    // Declare reading a file that may be absent - Purpose: The emitter compares before it writes
    fn storage_adapter_read_if_present(&self, location: &str) -> Outcome<Option<Vec<u8>>>;
    // Declare creating a file - Purpose: Never replace an existing file
    fn storage_adapter_create_new(&self, location: &str, bytes: &[u8]) -> Outcome<()>;
    // Declare preparing a directory - Purpose: Cloud stores have none, so this may do nothing
    fn storage_adapter_prepare_directory(&self, location: &str) -> Outcome<()>;
}

// Define the record called LocalStorage - Purpose: The always-built adapter for the local filesystem
pub struct LocalStorage;

// Define a function called storage_adapter_require_local with a location - Purpose: Refuse cloud addresses when no cloud part is built
fn storage_adapter_require_local(location: &str) -> Outcome<String> {
    // Parse the address - Purpose: Learn its platform
    let parsed = location_parse(location)?;
    // Conditional block: if the address is a cloud address, then refuse - Purpose: The default build makes no network call
    if parsed.platform != LocationPlatform::Local {
        // Return the refusal - Purpose: Name the features to build with
        return Err(error_model_unreadable(format!("{location} needs a cloud adapter; rebuild with the feature google_cloud, amazon_web_services or microsoft_azure")));
    }
    // Return the path - Purpose: Use it as typed
    Ok(parsed.path)
}

// Define a function called storage_adapter_check_size with a length and a location - Purpose: Apply the size limit the same way everywhere
pub fn storage_adapter_check_size(length: u64, location: &str) -> Outcome<()> {
    // Conditional block: if the file is too large, then refuse - Purpose: A huge file must not exhaust memory
    if length > STORAGE_ADAPTER_SIZE_LIMIT {
        // Return the refusal - Purpose: A configuration or schema error
        return Err(error_model_configuration(format!("{location} is larger than {STORAGE_ADAPTER_SIZE_LIMIT} bytes")));
    }
    // Return success - Purpose: The file is small enough
    Ok(())
}

// Define a function called storage_adapter_read_local with a path and a location - Purpose: Read at most one byte past the limit
fn storage_adapter_read_local(path: &str, location: &str) -> Outcome<Vec<u8>> {
    // Name the failure message - Purpose: Say which file could not be read
    let fail = |error: std::io::Error| error_model_unreadable(format!("cannot read {location}: {error}"));
    // Open the file - Purpose: A missing file is unreadable
    let file = std::fs::File::open(path).map_err(fail)?;
    // Create the buffer - Purpose: Hold the content
    let mut bytes = Vec::new();
    // Read with a hard stop - Purpose: Even an endless device cannot exhaust memory
    file.take(STORAGE_ADAPTER_SIZE_LIMIT + 1).read_to_end(&mut bytes).map_err(fail)?;
    // Check the size - Purpose: One byte over means too large
    storage_adapter_check_size(bytes.len() as u64, location)?;
    // Return the content - Purpose: Hand it to the parser
    Ok(bytes)
}

// Implement the adapter for local files - Purpose: The open source path
impl StorageAdapter for LocalStorage {
    // Define a function called storage_adapter_read_bytes - Purpose: Read a named file
    fn storage_adapter_read_bytes(&self, location: &str) -> Outcome<Vec<u8>> {
        // Read the local path - Purpose: Cloud addresses are refused first
        storage_adapter_read_local(&storage_adapter_require_local(location)?, location)
    }

    // Define a function called storage_adapter_read_if_present - Purpose: Look at an existing output file without following links
    fn storage_adapter_read_if_present(&self, location: &str) -> Outcome<Option<Vec<u8>>> {
        // Require a local path - Purpose: This adapter has no cloud part
        let path = storage_adapter_require_local(location)?;
        // Choose by what is there - Purpose: Only a plain file may be compared
        match std::fs::symlink_metadata(&path) {
            // Read a plain file - Purpose: Compare its content
            Ok(found) if found.file_type().is_file() => storage_adapter_read_local(&path, location).map(Some),
            // Refuse a link or folder - Purpose: A link could lead outside the directory
            Ok(_) => Err(error_model_configuration(format!("{location} exists and is not a plain file"))),
            // Report absence - Purpose: The file can be created
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            // Report other failures - Purpose: Never treat an unreadable file as absent
            Err(error) => Err(error_model_unreadable(format!("cannot read {location}: {error}"))),
        }
    }

    // Define a function called storage_adapter_create_new - Purpose: Write a file that does not exist yet
    fn storage_adapter_create_new(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Require a local path - Purpose: This adapter has no cloud part
        let path = storage_adapter_require_local(location)?;
        // Open only if absent and write - Purpose: Exclusive creation never follows a link
        std::fs::OpenOptions::new().write(true).create_new(true).open(&path).and_then(|mut file| file.write_all(bytes)).map_err(|error| error_model_unreadable(format!("cannot write {location}: {error}")))
    }

    // Define a function called storage_adapter_prepare_directory - Purpose: Make the output directory
    fn storage_adapter_prepare_directory(&self, location: &str) -> Outcome<()> {
        // Require a local path - Purpose: This adapter has no cloud part
        let path = storage_adapter_require_local(location)?;
        // Create it and its parents - Purpose: An existing directory is fine
        std::fs::create_dir_all(&path).map_err(|error| error_model_unreadable(format!("cannot create {location}: {error}")))
    }
}
