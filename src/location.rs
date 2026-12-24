// Import the error helper - Purpose: A bad address is a configuration error
use crate::error_model::{error_model_configuration, Outcome};

// Derive comparison - Purpose: Adapters branch on the platform
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the list called LocationPlatform - Purpose: The four places a file can live
pub enum LocationPlatform {
    // Name the local filesystem - Purpose: The open source baseline
    Local,
    // Name Google Cloud Storage - Purpose: gs addresses
    Google,
    // Name Amazon S3 - Purpose: s3 addresses
    Amazon,
    // Name Azure storage - Purpose: abfss addresses
    Azure,
}

// Derive printing - Purpose: Tests show parsed values
#[derive(Debug, Clone, PartialEq, Eq)]
// Define the record called ParsedLocation - Purpose: The parts of one address
pub struct ParsedLocation {
    // Hold the platform - Purpose: Choose the adapter
    pub platform: LocationPlatform,
    // Hold the bucket or container - Purpose: Empty for local paths
    pub container: String,
    // Hold the Azure account - Purpose: Present only in the long abfss form
    pub account: Option<String>,
    // Hold the path - Purpose: The local path or the object key
    pub path: String,
}

// Define a function called location_parse with a text - Purpose: Understand any of the four address forms
pub fn location_parse(text: &str) -> Outcome<ParsedLocation> {
    // Conditional block: if the text is empty, then refuse - Purpose: An empty address names nothing
    if text.is_empty() {
        // Return the refusal - Purpose: Say what was wrong
        return Err(error_model_configuration("a location must not be empty"));
    }
    // Conditional block: if there is no scheme, then the text is a local path - Purpose: Keep local paths exactly as typed
    let Some((scheme, rest)) = text.split_once("://") else {
        // Return the local form - Purpose: No parsing is needed
        return Ok(ParsedLocation { platform: LocationPlatform::Local, container: String::new(), account: None, path: text.to_string() });
    };
    // Choose the platform from the scheme - Purpose: Unknown schemes are refused
    let platform = match scheme {
        // Map gs - Purpose: Google Cloud Storage
        "gs" => LocationPlatform::Google,
        // Map s3 - Purpose: Amazon S3
        "s3" => LocationPlatform::Amazon,
        // Map abfss - Purpose: Azure storage
        "abfss" => LocationPlatform::Azure,
        // Refuse the rest - Purpose: Name the accepted schemes
        _ => return Err(error_model_configuration(format!("unknown location scheme in {text:?}; use gs://, s3://, abfss:// or a local path"))),
    };
    // Split the authority from the key - Purpose: A trailing slash carries no meaning
    let (authority, path) = rest.trim_end_matches('/').split_once('/').unwrap_or((rest.trim_end_matches('/'), ""));
    // Split an Azure account from the container - Purpose: abfss may name both
    let (container, account) = match (platform, authority.split_once('@')) {
        // Read the long Azure form - Purpose: The account is the first label of the host
        (LocationPlatform::Azure, Some((container, host))) => (container, host.split('.').next().map(str::to_string)),
        // Use the authority as it is - Purpose: Buckets and short containers
        _ => (authority, None),
    };
    // Conditional block: if the container or a path segment is empty or dotted, then refuse - Purpose: Never guess what was meant
    if container.is_empty() || (!path.is_empty() && path.split('/').any(|part| matches!(part, "" | "." | ".."))) {
        // Return the refusal - Purpose: Name the location
        return Err(error_model_configuration(format!("the location {text:?} has an empty or dotted part")));
    }
    // Return the parsed address - Purpose: Hand the parts to the adapter
    Ok(ParsedLocation { platform, container: container.to_string(), account, path: path.to_string() })
}
