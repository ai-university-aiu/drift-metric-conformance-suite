// Build these tests only with all three platforms - Purpose: They run the real program against local look-alikes
#![cfg(all(feature = "google_cloud", feature = "amazon_web_services", feature = "microsoft_azure"))]
// Include the shared helpers - Purpose: The vectors path
mod common;
// Import the vectors path - Purpose: Real content
use common::VECTORS;
// Import the encoder - Purpose: Sign the Azure container request
use base64::Engine;
// Import the signing tools - Purpose: Sign the Azure container request
use hmac::{Hmac, Mac};
// Import the store trait - Purpose: Put fixtures in place
use object_store::{ObjectStore, ObjectStoreExt};

// Name the public development key of the Azure look-alike - Purpose: Published by Microsoft, never a real secret
const AZURE_KEY: &str = "Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==";

// Define a function called enabled with a port - Purpose: Skip unless asked, and fail loudly when asked and nothing answers
fn enabled(port: u16) -> bool {
    // Conditional block: if the switch is off, then say so - Purpose: A silent pass would mislead
    if std::env::var("EMULATOR_TESTS").as_deref() != Ok("1") {
        // Print the note - Purpose: Visible with --nocapture
        println!("SKIPPED: set EMULATOR_TESTS=1 to run against the local emulator");
        // Return off - Purpose: Skip
        return false;
    }
    // Require the emulator - Purpose: Never claim a path that did not run
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok(), "no emulator on port {port}");
    // Return on - Purpose: Run the test
    true
}

// Define a function called bucket with a platform name - Purpose: A name no other tool uses
fn bucket(platform: &str) -> String { format!("drift-metric-suite-{platform}-{}", std::process::id()) }

// Define a function called curl with arguments - Purpose: One small request to a local look-alike, giving its status code
fn curl(arguments: &[&str]) -> String {
    // Run curl quietly - Purpose: Only the status code is printed
    let output = std::process::Command::new("curl").args(["-s", "-o", "/dev/null", "-w", "%{http_code}"]).args(arguments).output().expect("curl is needed");
    // Return the code - Purpose: Text such as 200
    String::from_utf8_lossy(&output.stdout).into_owned()
}

// Define a function called program with environment pairs and arguments - Purpose: Run the built program with an empty environment plus the emulator settings only, so no real credential can be picked up
fn program(environment: &[(&str, &str)], arguments: &[&str]) -> (i32, String, String) {
    // Run the program - Purpose: The real store factory is used
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_drift_metric_conformance_suite")).env_clear().envs(environment.iter().copied()).args(arguments).output().unwrap();
    // Return code and both streams - Purpose: Tests assert on them
    (output.status.code().unwrap_or(-1), String::from_utf8_lossy(&output.stdout).into_owned(), String::from_utf8_lossy(&output.stderr).into_owned())
}

// Define a function called fixtures - Purpose: The two files each platform test uploads
fn fixtures() -> [(&'static str, Vec<u8>); 2] {
    // Read the shipped files - Purpose: Vectors and the mixed results
    [("vectors.json", std::fs::read(VECTORS).unwrap()), ("results.csv", std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/conformance/results_mixed.csv")).unwrap())]
}

// Define a function called assert_reads with the environment and a root address - Purpose: A cloud check prints the same bytes as the local one
fn assert_reads(environment: &[(&str, &str)], root: &str) {
    // Run the check on cloud files - Purpose: Both inputs come from the store
    let (code, out, notes) = program(environment, &["check", "--vectors", &format!("{root}/vectors.json"), "--output", &format!("{root}/results.csv")]);
    // Compare with the recorded report - Purpose: Byte exact
    assert_eq!((code, out), (1, std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/conformance/expected_report_mixed.txt")).unwrap()), "{notes}");
    // A missing object is unreadable - Purpose: Exit three
    assert_eq!(program(environment, &["list_vectors", "--vectors", &format!("{root}/none.json")]).0, 3);
}

// Define a function called assert_writes with the environment and a root address - Purpose: Emit, repeat, and refuse a conflict
fn assert_writes(environment: &[(&str, &str)], root: &str) {
    // Name the arguments - Purpose: Emit into the store
    let arguments = ["emit_inputs", "--vectors", &format!("{root}/vectors.json"), "--directory", &format!("{root}/inputs")];
    // Emit twice - Purpose: The second run finds identical objects
    for _ in 0..2 {
        // Run - Purpose: Succeeds
        let (code, _, notes) = program(environment, &arguments);
        // Check - Purpose: Show the message on failure
        assert_eq!(code, 0, "{notes}");
    }
    // Change the suite name, so the manifest differs - Purpose: A conflict
    let changed = std::env::temp_dir().join(format!("drift_changed_{}.json", root.len()));
    // Write the changed vectors - Purpose: Local file
    std::fs::write(&changed, std::fs::read_to_string(VECTORS).unwrap().replace("drift_metric_starter_vectors", "other")).unwrap();
    // Emit again - Purpose: Refused with exit two
    assert_eq!(program(environment, &["emit_inputs", "--vectors", &changed.to_string_lossy(), "--directory", &format!("{root}/inputs")]).0, 2);
}

// Define a function called remove_google with a host, a bucket and object names - Purpose: Empty and remove what a test created, through the JSON interface
fn remove_google(host: &str, name: &str, objects: &[&str]) {
    // Loop block: for each object, delete it - Purpose: A bucket must be empty to be removed
    for object in objects {
        // Delete it - Purpose: The result is not part of the test
        curl(&["-X", "DELETE", &format!("http://{host}/storage/v1/b/{name}/o/{}", object.replace('/', "%2F"))]);
    }
    // Remove the bucket - Purpose: Leave the shared emulator clean
    curl(&["-X", "DELETE", &format!("http://{host}/storage/v1/b/{name}")]);
}

// Define a function called upload with a store - Purpose: Put both fixtures through the store client
fn upload(store: &dyn ObjectStore) {
    // Build a runtime - Purpose: The client is asynchronous
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    // Loop block: for each fixture, put it - Purpose: In place before the program runs
    for (name, bytes) in fixtures() {
        // Put the object - Purpose: Fail the test on error
        runtime.block_on(store.put(&name.into(), bytes.into())).unwrap();
    }
}

// Define a function called empty with a store - Purpose: Delete every object a test made
fn empty(store: &dyn ObjectStore) {
    // Build a runtime - Purpose: The client is asynchronous
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    // List then delete each object - Purpose: Leave nothing behind
    runtime.block_on(async {
        // Collect the listing - Purpose: Names to delete
        let found: Vec<object_store::ObjectMeta> = futures::TryStreamExt::try_collect(store.list(None)).await.unwrap();
        // Loop block: for each object, delete it - Purpose: One request each
        for item in found {
            // Delete it - Purpose: Fail the test on error
            store.delete(&item.location).await.unwrap();
        }
    });
}

// Define the test - Purpose: Amazon form against moto
#[test]
// Define a function called test_amazon_against_emulator - Purpose: Read, write, repeat and conflict
fn test_amazon_against_emulator() {
    // Skip unless asked - Purpose: Plain cargo test uses no network
    if !enabled(5001) { return; }
    // Create the bucket - Purpose: Own name
    let name = bucket("amazon");
    // Send the request - Purpose: moto accepts it unsigned
    assert_eq!(curl(&["-X", "PUT", &format!("http://127.0.0.1:5001/{name}")]), "200");
    // Open a client for fixtures - Purpose: Dummy credentials only
    let client = object_store::aws::AmazonS3Builder::new().with_bucket_name(&name).with_endpoint("http://127.0.0.1:5001").with_allow_http(true).with_region("us-east-1").with_access_key_id("test").with_secret_access_key("test").build().unwrap();
    // Put the fixtures - Purpose: In place before the program runs
    upload(&client);
    // Name the program settings - Purpose: Standard variables
    let environment = [("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "test"), ("AWS_SECRET_ACCESS_KEY", "test")];
    // Check reading - Purpose: Same report
    assert_reads(&environment, &format!("s3://{name}"));
    // Check writing - Purpose: Safe writing on a store
    assert_writes(&environment, &format!("s3://{name}"));
    // Empty the bucket - Purpose: A bucket must be empty to be removed
    empty(&client);
    // Remove the bucket - Purpose: Leave the shared emulator clean
    assert_eq!(curl(&["-X", "DELETE", &format!("http://127.0.0.1:5001/{name}")]), "204");
}

// Define a function called azure_container with a method and a name - Purpose: Create or delete a container with a signed request
fn azure_container(method: &str, name: &str) -> String {
    // Read the date - Purpose: Part of the signed text
    let date = String::from_utf8(std::process::Command::new("date").args(["-u", "+%a, %d %b %Y %H:%M:%S GMT"]).env("LC_ALL", "C").output().unwrap().stdout).unwrap().trim().to_string();
    // Build the text to sign - Purpose: The published shared key layout
    let text = format!("{method}\n{}x-ms-date:{date}\nx-ms-version:2021-08-06\n/devstoreaccount1/devstoreaccount1/{name}\nrestype:container", "\n".repeat(11));
    // Sign it - Purpose: HMAC over SHA-256 with the development key
    let mut signer = Hmac::<sha2::Sha256>::new_from_slice(&base64::engine::general_purpose::STANDARD.decode(AZURE_KEY).unwrap()).unwrap();
    // Feed the text - Purpose: The message
    signer.update(text.as_bytes());
    // Encode the signature - Purpose: The header form
    let signature = base64::engine::general_purpose::STANDARD.encode(signer.finalize().into_bytes());
    // Send the request - Purpose: Give the status code
    curl(&["-X", method, "-H", &format!("x-ms-date: {date}"), "-H", "x-ms-version: 2021-08-06", "-H", "Content-Type:", "-H", "Content-Length: 0", "-H", &format!("Authorization: SharedKey devstoreaccount1:{signature}"), &format!("http://127.0.0.1:10000/devstoreaccount1/{name}?restype=container")])
}

// Define the test - Purpose: Azure form against Azurite
#[test]
// Define a function called test_azure_against_emulator - Purpose: Read, write, repeat and conflict
fn test_azure_against_emulator() {
    // Skip unless asked - Purpose: Plain cargo test uses no network
    if !enabled(10000) { return; }
    // Create the container - Purpose: Own name
    let name = bucket("azure");
    // Send the request - Purpose: Created
    assert_eq!(azure_container("PUT", &name), "201");
    // Upload the fixtures - Purpose: The client knows the development account
    upload(&object_store::azure::MicrosoftAzureBuilder::new().with_container_name(&name).with_use_emulator(true).build().unwrap());
    // Check reading - Purpose: Same report
    assert_reads(&[("AZURE_STORAGE_USE_EMULATOR", "true")], &format!("abfss://{name}"));
    // Check writing - Purpose: Safe writing on a store
    assert_writes(&[("AZURE_STORAGE_USE_EMULATOR", "true")], &format!("abfss://{name}"));
    // Remove the container - Purpose: Leave the emulator clean
    assert_eq!(azure_container("DELETE", &name), "202");
}

// Define the test - Purpose: Google form reading against fake-gcs-server
#[test]
// Define a function called test_google_reading_against_emulator - Purpose: This look-alike refuses the upload the client sends
fn test_google_reading_against_emulator() {
    // Skip unless asked - Purpose: Plain cargo test uses no network
    if !enabled(4443) { return; }
    // Create the bucket - Purpose: Own name
    let name = bucket("google");
    // Send the request - Purpose: JSON interface
    assert_eq!(curl(&["-X", "POST", "-H", "content-type: application/json", "-d", &format!("{{\"name\":\"{name}\"}}"), "http://127.0.0.1:4443/storage/v1/b"]), "200");
    // Loop block: for each fixture, upload it through the JSON interface - Purpose: In place before the program runs
    for (object, bytes) in fixtures() {
        // Stage the bytes - Purpose: curl reads a file
        let staged = std::env::temp_dir().join(format!("{name}-{object}"));
        // Write them - Purpose: Exact bytes
        std::fs::write(&staged, bytes).unwrap();
        // Upload - Purpose: Media upload
        assert_eq!(curl(&["-X", "POST", "-H", "content-type: application/octet-stream", "--data-binary", &format!("@{}", staged.display()), &format!("http://127.0.0.1:4443/upload/storage/v1/b/{name}/o?uploadType=media&name={object}")]), "200");
    }
    // Check reading - Purpose: Same report
    assert_reads(&[("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")], &format!("gs://{name}"));
    // A refused upload is reported, never claimed as written - Purpose: Exit three
    assert_eq!(program(&[("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")], &["emit_inputs", "--vectors", &format!("gs://{name}/vectors.json"), "--directory", &format!("gs://{name}/inputs")]).0, 3);
    // Remove the bucket and fixtures - Purpose: Leave the shared emulator clean
    remove_google("127.0.0.1:4443", &name, &["vectors.json", "results.csv"]);
}

// Define the test - Purpose: The Google write request against Google's storage-testbench
#[test]
// Define a function called test_google_writing_against_testbench - Purpose: Prove the bytes arrive, within that emulator's limits
fn test_google_writing_against_testbench() {
    // Skip unless asked - Purpose: Plain cargo test uses no network
    if !enabled(9000) { return; }
    // Create the bucket - Purpose: Own name
    let name = bucket("testbench");
    // Send the request - Purpose: JSON interface
    assert_eq!(curl(&["-X", "POST", "-H", "content-type: application/json", "-d", &format!("{{\"name\":\"{name}\"}}"), "http://127.0.0.1:9000/storage/v1/b?project=test"]), "200");
    // Open the program's own emulator opener - Purpose: The same settings the program uses, naming only the local host
    let store = drift_metric_conformance_suite::platform_google_cloud::platform_google_cloud_open_emulator_store(&name, "127.0.0.1:9000").unwrap();
    // Build a runtime - Purpose: The client is asynchronous
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    // Put with create mode, as the adapter does - Purpose: The testbench answer lacks headers the client wants
    let answer = runtime.block_on(store.put_opts(&"written.txt".into(), "hello".into(), object_store::PutMode::Create.into()));
    // Print the client's view - Purpose: Seen with --nocapture
    println!("testbench put answer: {:?}", answer.map(|_| "accepted").map_err(|error| error.to_string()));
    // Read back through the JSON interface - Purpose: Independent proof that the bytes arrived
    let read = std::process::Command::new("curl").args(["-s", &format!("http://127.0.0.1:9000/storage/v1/b/{name}/o/written.txt?alt=media")]).output().unwrap();
    // Compare - Purpose: Exact bytes
    assert_eq!(read.stdout, b"hello");
    // Remove the bucket and object - Purpose: Leave the shared emulator clean
    remove_google("127.0.0.1:9000", &name, &["written.txt"]);
}
