//! The server's certificate: its own, or one from files.

use std::path::Path;
use std::sync::Arc;

use rustls::ServerConfig;
use rustls::crypto::ring;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use sha2::{Digest, Sha256};

use super::private;

pub const CERTIFICATE: &str = "certificate.pem";
pub const KEY: &str = "certificate-key.pem";

pub struct Tls {
    pub config: Arc<ServerConfig>,
    /// SHA-256 of the certificate, in hexadecimal.
    pub print: String,
}

/// Makes the certificate the first time. It stays, as the app knows the server by it.
fn make(folder: &Path, host: &str) -> Result<(), String> {
    let made = rcgen::generate_simple_self_signed([host.to_string()]);
    let made = made.map_err(|e| format!("A certificate can't be made for {host}: {e}"))?;
    // The one without which the other is made anew comes last.
    let write = |name: &str, text: &str| {
        private::replace(&folder.join(name), text)
            .map_err(|e| format!("The certificate can't be written: {e}"))
    };
    write(KEY, &made.signing_key.serialize_pem())?;
    write(CERTIFICATE, &made.cert.pem())
}

pub fn own(folder: &Path, host: &str) -> Result<Tls, String> {
    let certificate = folder.join(CERTIFICATE);
    if !certificate.exists() {
        make(folder, host)?;
    }
    from_files(&certificate, &folder.join(KEY)).map_err(|why| {
        format!(
            "The server's own certificate is broken: {why}\n\
             Copy {CERTIFICATE} and {KEY} back from a backup of {folder}. Without one, delete both, \
             and the server makes a new certificate. Then everybody has to be invited again.",
            folder = folder.display()
        )
    })
}

pub fn from_files(certificate: &Path, key: &Path) -> Result<Tls, String> {
    let told = |path: &Path, e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let chain = CertificateDer::pem_file_iter(certificate)
        .and_then(Iterator::collect::<Result<Vec<_>, _>>)
        .map_err(|e| told(certificate, &e))?;
    let first = chain
        .first()
        .ok_or_else(|| told(certificate, &"there is no certificate in it"))?;
    let print = Sha256::digest(first);
    let print = print.iter().map(|b| format!("{b:02x}")).collect();
    let key_ = PrivateKeyDer::from_pem_file(key).map_err(|e| told(key, &e))?;
    #[expect(
        deprecated,
        reason = "it builds everywhere without other tools; the other one needs a C toolchain"
    )]
    let provider = ring::default_provider();
    let config = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .and_then(|c| c.with_no_client_auth().with_single_cert(chain, key_))
        .map_err(|e| told(certificate, &e))?;
    Ok(Tls {
        config: Arc::new(config),
        print,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_certificate_is_made_once() {
        let folder = tempfile::tempdir().unwrap();
        let first = own(folder.path(), "example.org").unwrap().print;
        assert_eq!(first.len(), 64);
        assert_eq!(own(folder.path(), "other.org").unwrap().print, first);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let key = std::fs::metadata(folder.path().join(KEY)).unwrap();
            assert_eq!(key.permissions().mode() & 0o777, 0o600);
        }
        std::fs::remove_file(folder.path().join(CERTIFICATE)).unwrap();
        assert_ne!(own(folder.path(), "example.org").unwrap().print, first);
        for name in [CERTIFICATE, KEY] {
            let path = folder.path().join(name);
            let whole = std::fs::read_to_string(&path).unwrap();
            for broken in ["", &whole[..whole.len() / 2]] {
                std::fs::write(&path, broken).unwrap();
                let told = own(folder.path(), "example.org").err().unwrap();
                assert!(told.contains("backup") && told.contains(name), "{told}");
            }
            std::fs::write(&path, whole).unwrap();
        }
        assert!(own(folder.path(), "example.org").is_ok());
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 2);
    }
}
