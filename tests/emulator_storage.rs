// Build these tests only with cloud support - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Bring in the shared helpers - Purpose: Synthetic data
mod common;
// Import the helpers - Purpose: Use them by short names
use common::*;
// Import the process runner - Purpose: Run the program and the setup tools
use std::process::Command;

// Define the Azurite setup script - Purpose: Create a container with the published development key, which is not a secret
const AZURE_CONTAINER: &str = r#"
import base64,hashlib,hmac,sys,urllib.request,email.utils
key=base64.b64decode("Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==")
name=sys.argv[1]; date=email.utils.formatdate(usegmt=True)
text=f"PUT\n\n\n\n\n\n\n\n\n\n\n\nx-ms-date:{date}\nx-ms-version:2021-08-06\n/devstoreaccount1/devstoreaccount1/{name}\nrestype:container"
sig=base64.b64encode(hmac.new(key,text.encode(),hashlib.sha256).digest()).decode()
urllib.request.urlopen(urllib.request.Request(f"http://127.0.0.1:10000/devstoreaccount1/{name}?restype=container",method="PUT",headers={"x-ms-date":date,"x-ms-version":"2021-08-06","Authorization":"SharedKey devstoreaccount1:"+sig,"Content-Length":"0"}))
"#;

// Define a function called enabled with a name - Purpose: Keep cargo test off the network unless asked
fn enabled(name: &str) -> bool {
    // Read the switch - Purpose: One means run
    let on = std::env::var("EMULATOR_TESTS").is_ok_and(|v| v == "1");
    // Conditional block: off - Purpose: Say that nothing was tested
    if !on { println!("SKIPPED {name}: set EMULATOR_TESTS=1 to run against the local emulator"); }
    // Return the switch - Purpose: The caller decides
    on
}

// Define a function called tool with a program and arguments - Purpose: Run one setup command that must succeed
fn tool(program: &str, arguments: &[&str]) {
    // Assert success - Purpose: A silent setup failure would mislead
    assert!(Command::new(program).args(arguments).output().unwrap().status.success(), "setup with {program} failed; is the emulator running?");
}

// Define a function called run_with with environment pairs and arguments - Purpose: Run the program pointed at an emulator
fn run_with(environment: &[(&str, &str)], arguments: &[&str]) -> (i32, String) {
    // Run it - Purpose: Only the given variables point anywhere
    let output = Command::new(env!("CARGO_BIN_EXE_proxy_feature_scan")).args(arguments).envs(environment.iter().copied()).output().unwrap();
    // Return code and messages - Purpose: For assertions
    (output.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)))
}

// Define a function called local_inputs - Purpose: Save the three inputs in a folder and give their paths
fn local_inputs() -> (std::path::PathBuf, [String; 3]) {
    // Make the folder - Purpose: Hold the files
    let folder = scratch_folder();
    // Name a path helper - Purpose: Shorten lines
    let paths = ["table.csv", "protected.json", "policy.json"].map(|n| folder.join(n).to_string_lossy().into_owned());
    // Loop block: write each - Purpose: Seeds for the emulators
    for (path, text) in paths.iter().zip([synthetic_table(200), PROTECTED.to_string(), POLICY.to_string()]) { std::fs::write(path, text).unwrap(); }
    // Return both - Purpose: For upload
    (folder, paths)
}

// Define a function called round_trip with environment and a base address - Purpose: Check reading three objects and writing the report
fn round_trip(environment: &[(&str, &str)], base: &str) {
    // Name the objects - Purpose: Inputs and output
    let [table, protected, policy, report] = ["in/table.csv", "in/protected.json", "in/policy.json", "out/report.json"].map(|n| format!("{base}/{n}"));
    // Run the gate - Purpose: Planted proxy gives one
    let (code, text) = run_with(environment, &["check", "--input", &table, "--protected", &protected, "--policy", &policy, "--output", &report]);
    // Assert the finding - Purpose: Reads and write worked
    assert_eq!(code, 1, "{text}");
    // Read the report back - Purpose: The bytes landed
    let (code, text) = run_with(environment, &["explain", "--report", &report, "--feature", "postal_code"]);
    // Assert the content - Purpose: Same answer
    assert!(code == 0 && text.contains("over_policy"), "{text}");
}

// Mark a test - Purpose: Amazon form against moto
#[test]
// Define the test called amazon_form_against_moto - Purpose: Check that amazon form against moto
fn amazon_form_against_moto() {
    // Conditional block: switched off - Purpose: Skip
    if !enabled("moto") { return; }
    // Name the bucket - Purpose: Unique to this tool and run
    let bucket = format!("proxy-feature-scan-{}", std::process::id());
    // Create it - Purpose: Setup
    tool("curl", &["-sf", "-X", "PUT", &format!("http://127.0.0.1:5001/{bucket}")]);
    // Save the inputs - Purpose: To upload
    let (folder, paths) = local_inputs();
    // Loop block: upload each - Purpose: Seed
    for (path, name) in paths.iter().zip(["table.csv", "protected.json", "policy.json"]) { tool("curl", &["-sf", "-X", "PUT", "-H", "Content-Type: application/octet-stream", "--data-binary", &format!("@{path}"), &format!("http://127.0.0.1:5001/{bucket}/in/{name}")]); }
    // Run the round trip - Purpose: Dummy credentials only
    round_trip(&[("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "dummy"), ("AWS_SECRET_ACCESS_KEY", "dummy")], &format!("s3://{bucket}"));
    // Remove the folder - Purpose: Tidy
    let _ = std::fs::remove_dir_all(folder);
}

// Mark a test - Purpose: Azure form against Azurite
#[test]
// Define the test called azure_form_against_azurite - Purpose: Check that azure form against azurite
fn azure_form_against_azurite() {
    // Conditional block: switched off - Purpose: Skip
    if !enabled("Azurite") { return; }
    // Name the container - Purpose: Unique to this tool and run
    let container = format!("proxy-feature-scan-{}", std::process::id());
    // Create it - Purpose: Setup
    tool("python3", &["-I", "-c", AZURE_CONTAINER, &container]);
    // Name the variables - Purpose: The library's emulator switch
    let environment = [("AZURE_STORAGE_USE_EMULATOR", "true")];
    // Save the inputs - Purpose: To upload
    let (folder, paths) = local_inputs();
    // Make the adapter seed through the program's own write path - Purpose: Azurite needs signed requests
    let store = std::sync::Arc::new(object_store::azure::MicrosoftAzureBuilder::new().with_use_emulator(true).with_container_name(&container).build().unwrap());
    // Build a runtime - Purpose: The library is asynchronous
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    // Loop block: upload each - Purpose: Seed
    for (path, name) in paths.iter().zip(["table.csv", "protected.json", "policy.json"]) { runtime.block_on(object_store::ObjectStoreExt::put(store.as_ref(), &format!("in/{name}").into(), std::fs::read(path).unwrap().into())).unwrap(); }
    // Run the round trip - Purpose: Short address form
    round_trip(&environment, &format!("abfss://{container}"));
    // Remove the folder - Purpose: Tidy
    let _ = std::fs::remove_dir_all(folder);
}

// Mark a test - Purpose: Google form reading against fake-gcs-server
#[test]
// Define the test called google_form_reading_against_fake_gcs - Purpose: Check that google form reading against fake gcs
fn google_form_reading_against_fake_gcs() {
    // Conditional block: switched off - Purpose: Skip
    if !enabled("fake-gcs-server") { return; }
    // Name the bucket - Purpose: Unique to this tool and run
    let bucket = format!("proxy-feature-scan-{}", std::process::id());
    // Create it - Purpose: Setup
    tool("curl", &["-sf", "-X", "POST", "-H", "Content-Type: application/json", "-d", &format!("{{\"name\":\"{bucket}\"}}"), "http://127.0.0.1:4443/storage/v1/b"]);
    // Save the inputs - Purpose: To upload
    let (folder, paths) = local_inputs();
    // Loop block: upload each - Purpose: Seed through the JSON interface
    for (path, name) in paths.iter().zip(["table.csv", "protected.json", "policy.json"]) { tool("curl", &["-sf", "-X", "POST", "--data-binary", &format!("@{path}"), &format!("http://127.0.0.1:4443/upload/storage/v1/b/{bucket}/o?uploadType=media&name=in/{name}")]); }
    // Name the report file - Purpose: This emulator refuses the library's upload, so write locally
    let report = folder.join("report.json").to_string_lossy().into_owned();
    // Run the gate reading from the emulator - Purpose: Planted proxy gives one
    let (code, text) = run_with(&[("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")], &["check", "--input", &format!("gs://{bucket}/in/table.csv"), "--protected", &format!("gs://{bucket}/in/protected.json"), "--policy", &format!("gs://{bucket}/in/policy.json"), "--output", &report]);
    // Assert the finding - Purpose: Reading worked
    assert_eq!(code, 1, "{text}");
    // Remove the folder - Purpose: Tidy
    let _ = std::fs::remove_dir_all(folder);
}
