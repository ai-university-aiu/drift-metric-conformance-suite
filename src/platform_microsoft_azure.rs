// Import the error helper - Purpose: A store that cannot be opened is unreadable
use crate::error_model::{error_model_unreadable, Outcome};
// Import the store trait and Azure builder - Purpose: The open source client
use object_store::{azure::MicrosoftAzureBuilder, ObjectStore};
// Import the shared pointer - Purpose: Stores are shared
use std::sync::Arc;

// Define a function called platform_microsoft_azure_open_store with a container and an account - Purpose: Open a container with the standard Azure variables
pub fn platform_microsoft_azure_open_store(container: &str, account: Option<&str>) -> Outcome<Arc<dyn ObjectStore>> {
    // Read the settings from the environment - Purpose: The program never handles a secret itself
    let mut builder = MicrosoftAzureBuilder::from_env().with_container_name(container);
    // Conditional block: if the address names an account, then use it - Purpose: The long abfss form wins
    if let Some(name) = account {
        // Set the account - Purpose: Address the right storage account
        builder = builder.with_account(name);
    }
    // Build the store - Purpose: Report failures with exit code three
    builder.build().map(|store| Arc::new(store) as Arc<dyn ObjectStore>).map_err(|error| error_model_unreadable(format!("cannot open the Azure container {container}: {error}")))
}
