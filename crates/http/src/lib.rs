//! Shared asynchronous HTTP construction and execution for Restazy.

#![forbid(unsafe_code)]

mod cache;
mod engine;
mod error;
mod identity;
mod inspection;
pub use inspection::{CertificateInspection, CertificateMetadata};
mod pkcs12;
mod request;
mod response;

pub use cache::{ResponseBodyFile, ResponseCache};
pub use engine::{HttpEngine, HttpProgress, StreamedHttpResponse};
pub use error::{HttpError, Pkcs12Error};
pub use identity::ClientIdentity;
pub use response::{HttpResponse, ResponseHeader};

use std::path::PathBuf;

/// Maximum response body retained by the default in-memory execution methods.
pub const MAX_IN_MEMORY_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

/// Filesystem context used while constructing request bodies.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExecutionOptions {
    /// Base directory for relative request-body file paths.
    pub base_directory: Option<PathBuf>,
    /// Selected PEM or PKCS#12 identity; each authenticated execution gets its own client.
    pub client_identity: Option<ClientIdentity>,
    /// Shared cache used for automatically managed large-response spool files.
    ///
    /// When absent, the complete large body is drained without being retained.
    pub response_cache: Option<ResponseCache>,
    /// Whether TLS certificates and hostnames are verified. Defaults to `true`.
    ///
    /// Disabling verification accepts any certificate and is intended only for
    /// local development against self-signed endpoints.
    pub verify_ssl: bool,
}

impl Default for ExecutionOptions {
    fn default() -> Self {
        Self {
            base_directory: None,
            client_identity: None,
            response_cache: None,
            verify_ssl: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ExecutionOptions;

    #[test]
    fn ssl_verification_is_on_by_default() {
        assert!(ExecutionOptions::default().verify_ssl);
    }
}
