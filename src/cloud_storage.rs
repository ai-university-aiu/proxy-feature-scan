// Import the error type - Purpose: Every failure is a location error
use crate::error_model::ToolError;
// Import the storage seam - Purpose: The adapter implements it
use crate::location::Storage;
// Import the platform builders - Purpose: The only place vendor clients are named
use object_store::{aws::AmazonS3Builder, azure::MicrosoftAzureBuilder, gcp::{GcpCredential, GcpCredentialProvider, GoogleCloudStorageBuilder}};
// Import the store pieces - Purpose: One interface for all three platforms
use object_store::{ObjectStore, ObjectStoreExt, StaticCredentialProvider, path::Path as ObjectPath};
// Import shared ownership - Purpose: Stores are shared values
use std::sync::Arc;

// Define the structure called CloudLocation - Purpose: A parsed cloud address
pub struct CloudLocation {
    // Field holding the scheme - Purpose: Chooses the platform
    pub scheme: String,
    // Field holding the bucket or container - Purpose: Where to look
    pub container: String,
    // Field holding the Azure account when written in the address - Purpose: Optional
    pub account: Option<String>,
    // Field holding the object path - Purpose: Which object
    pub path: String,
}

// Define a function called cloud_storage_parse with an address - Purpose: Split it or refuse it
pub fn cloud_storage_parse(location: &str) -> Result<CloudLocation, ToolError> {
    // Name the refusal - Purpose: One message for every bad address
    let refuse = || ToolError::input(&format!("{location} is not a gs://, s3:// or abfss:// object address"));
    // Split off the scheme - Purpose: Platform choice
    let (scheme, rest) = location.split_once("://").ok_or_else(refuse)?;
    // Split the container from the path - Purpose: Both are required
    let (host, path) = rest.split_once('/').ok_or_else(refuse)?;
    // Conditional block: unknown scheme or an empty or dotted segment - Purpose: Never guess
    if !["gs", "s3", "abfss"].contains(&scheme) || host.is_empty() || path.split('/').any(|part| part.is_empty() || part == "." || part == "..") { return Err(refuse()); }
    // Conditional block: the long Azure form - Purpose: Take the account from the host
    let (container, account) = match host.split_once('@') {
        // Account form on Azure only - Purpose: The documented suffix is required
        Some((container, domain)) if scheme == "abfss" => (container, Some(domain.strip_suffix(".dfs.core.windows.net").filter(|a| !a.is_empty()).ok_or_else(refuse)?)),
        // An at sign elsewhere - Purpose: Refuse it
        Some(_) => return Err(refuse()),
        // Short form - Purpose: The account comes from the environment
        None => (host, None),
    };
    // Conditional block: empty container - Purpose: Refuse it
    if container.is_empty() { return Err(refuse()); }
    // Return the parts - Purpose: Ready to open
    Ok(CloudLocation { scheme: scheme.into(), container: container.into(), account: account.map(str::to_string), path: path.into() })
}

// Define the trait called CloudStoreFactory - Purpose: The seam where tests replace the platform
pub trait CloudStoreFactory {
    // Declare opening a store - Purpose: One store for a container
    fn cloud_storage_open_store(&self, location: &CloudLocation) -> Result<Arc<dyn ObjectStore>, ToolError>;
}

// Define the structure called EnvironmentStoreFactory - Purpose: Each platform's standard credential search
pub struct EnvironmentStoreFactory;

// Implement the real factory - Purpose: Choose the builder by scheme
impl CloudStoreFactory for EnvironmentStoreFactory {
    // Define opening - Purpose: One arm per platform
    fn cloud_storage_open_store(&self, location: &CloudLocation) -> Result<Arc<dyn ObjectStore>, ToolError> {
        // Name the failure - Purpose: The library text could name a credential file
        let failed = |_| ToolError::input(&format!("the cloud store for {}://{} could not be set up; check the standard credentials and settings", location.scheme, location.container));
        // Conditional block: choose the platform - Purpose: Three adapters
        Ok(match location.scheme.as_str() {
            // Amazon - Purpose: Standard variables and attached roles
            "s3" => Arc::new(AmazonS3Builder::from_env().with_bucket_name(&location.container).build().map_err(failed)?),
            // Azure - Purpose: Standard variables and attached identities
            "abfss" => {
                // Start from the environment - Purpose: Credential search
                let mut builder = MicrosoftAzureBuilder::from_env().with_container_name(&location.container);
                // Conditional block: the address names the account - Purpose: Use it
                if let Some(account) = &location.account { builder = builder.with_account(account); }
                // Build the store - Purpose: Finish
                Arc::new(builder.build().map_err(failed)?)
            }
            // Google - Purpose: Standard variables, files and attached identities
            _ => {
                // Start from the environment - Purpose: Credential search
                let mut builder = GoogleCloudStorageBuilder::from_env().with_bucket_name(&location.container);
                // Read the standard emulator variable - Purpose: A local look-alike needs no credential
                let emulator = std::env::var("STORAGE_EMULATOR_HOST").unwrap_or_default();
                // Conditional block: an emulator is named - Purpose: Point at it with a placeholder that is not a secret
                if !emulator.trim().is_empty() {
                    // Add the plain web scheme when missing - Purpose: A bare host and port is allowed
                    let base = if emulator.contains("://") { emulator.trim().to_string() } else { format!("http://{}", emulator.trim()) };
                    // Make the placeholder - Purpose: Stop any search for a real credential
                    let placeholder: GcpCredentialProvider = Arc::new(StaticCredentialProvider::new(GcpCredential { bearer: "local-emulator-placeholder".into() }));
                    // Apply the settings - Purpose: Unsigned requests to the look-alike
                    builder = builder.with_base_url(&base).with_skip_signature(true).with_credentials(placeholder);
                }
                // Build the store - Purpose: Finish
                Arc::new(builder.build().map_err(failed)?)
            }
        })
    }
}

// Define the structure called CloudStorage - Purpose: Read and write through any factory
pub struct CloudStorage<F>(pub F);

// Implement the helpers - Purpose: Shared by reading and writing
impl<F: CloudStoreFactory> CloudStorage<F> {
    // Define a function called cloud_storage_open with an address - Purpose: Parse, open and make a runtime
    fn cloud_storage_open(&self, location: &str) -> Result<(Arc<dyn ObjectStore>, ObjectPath, tokio::runtime::Runtime), ToolError> {
        // Parse the address - Purpose: Refuse bad ones first
        let parsed = cloud_storage_parse(location)?;
        // Open the store - Purpose: Through the seam
        let store = self.0.cloud_storage_open_store(&parsed)?;
        // Build the object path - Purpose: The library form
        let path = ObjectPath::parse(&parsed.path).map_err(|_| ToolError::input(&format!("{location} has a path the storage library refuses")))?;
        // Build a small runtime - Purpose: The library is asynchronous
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| ToolError::internal("the runtime could not start"))?;
        // Return the three - Purpose: Ready to use
        Ok((store, path, runtime))
    }
}

// Implement the seam - Purpose: Cloud objects behave like files
impl<F: CloudStoreFactory> Storage for CloudStorage<F> {
    // Define reading - Purpose: Check the size before taking the bytes
    fn location_read(&self, location: &str, limit: u64) -> Result<Vec<u8>, ToolError> {
        // Open - Purpose: Store, path and runtime
        let (store, path, runtime) = self.cloud_storage_open(location)?;
        // Name the failure - Purpose: The address is safe to print
        let failed = |_| ToolError::input(&format!("cannot read {location}"));
        // Run the request - Purpose: Wait for the answer
        runtime.block_on(async {
            // Ask for the object - Purpose: The answer carries the size
            let found = store.get(&path).await.map_err(failed)?;
            // Conditional block: over the limit - Purpose: Refuse before downloading
            if found.meta.size > limit { return Err(ToolError::input(&format!("{location} is over the size limit of {limit} bytes"))); }
            // Take the bytes - Purpose: Whole object
            Ok(found.bytes().await.map_err(failed)?.to_vec())
        })
    }
    // Define writing - Purpose: One whole object
    fn location_write(&self, location: &str, bytes: &[u8]) -> Result<(), ToolError> {
        // Open - Purpose: Store, path and runtime
        let (store, path, runtime) = self.cloud_storage_open(location)?;
        // Put the object - Purpose: Report a failure without the library text
        runtime.block_on(store.put(&path, bytes.to_vec().into())).map(|_| ()).map_err(|_| ToolError::input(&format!("cannot write {location}")))
    }
}
