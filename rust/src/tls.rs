//! Persistent self-signed TLS identity (tls.go) and the rustls server config.

use crate::util::{atomic_write, hex_upper, Time};
use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Validates that `cert`/`key` load and belong together; returns the leaf DER.
pub fn load_pair(cert: &Path, key: &Path) -> Result<(Vec<CertificateDer<'static>>, PrivateKeyDer<'static>), String> {
    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(cert).map_err(|e| format!("tls: failed to find any PEM data in certificate input: {e}"))?.collect::<Result<_, _>>().map_err(|e| format!("tls: {e}"))?;
    if certs.is_empty() {
        return Err("tls: failed to find any PEM data in certificate input".into());
    }
    let private = PrivateKeyDer::from_pem_file(key).map_err(|e| format!("tls: failed to find any PEM data in key input: {e}"))?;
    let signer = rustls::crypto::ring::sign::any_supported_type(&private).map_err(|e| format!("tls: {e}"))?;
    let certified = rustls::sign::CertifiedKey::new(certs.clone(), signer);
    certified.keys_match().map_err(|e| format!("tls: private key does not match public key: {e}"))?;
    Ok((certs, private))
}

pub fn server_config(cert: &Path, key: &Path) -> Result<Arc<rustls::ServerConfig>, String> {
    let (certs, private) = load_pair(cert, key)?;
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
        .map_err(|e| e.to_string())?
        .with_no_client_auth()
        .with_single_cert(certs, private)
        .map_err(|e| e.to_string())?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

// --- minimal DER walking, enough to read the certificate validity ---------

fn der_read(data: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let tag = *data.first()?;
    let l = *data.get(1)? as usize;
    let (len, off) = if l < 0x80 {
        (l, 2)
    } else {
        let n = l & 0x7f;
        if n == 0 || n > 4 {
            return None;
        }
        let mut v = 0usize;
        for i in 0..n {
            v = (v << 8) | *data.get(2 + i)? as usize;
        }
        (v, 2 + n)
    };
    let body = data.get(off..off + len)?;
    Some((tag, body, &data[off + len..]))
}

fn der_time(tag: u8, body: &[u8]) -> Option<i64> {
    let text = std::str::from_utf8(body).ok()?;
    let (digits, year_len) = if tag == 0x17 { (text, 2) } else { (text, 4) };
    let year: i64 = digits.get(..year_len)?.parse().ok()?;
    let year = if tag == 0x17 { if year >= 50 { 1900 + year } else { 2000 + year } } else { year };
    let n = |i: usize| -> Option<i64> { digits.get(year_len + i..year_len + i + 2)?.parse().ok() };
    let (mo, d, h, mi, s) = (n(0)?, n(2)?, n(4)?, n(6)?, n(8).unwrap_or(0));
    Some(crate::util::days_from_civil(year, mo, d) * 86400 + h * 3600 + mi * 60 + s)
}

/// (notBefore, notAfter) as Unix seconds from a DER certificate.
pub fn cert_validity(der: &[u8]) -> Option<(i64, i64)> {
    let (_, cert, _) = der_read(der)?;
    let (_, tbs, _) = der_read(cert)?;
    let mut rest = tbs;
    let (tag, _, next) = der_read(rest)?;
    rest = if tag == 0xa0 { next } else { rest };
    let (_, _, rest) = der_read(rest)?; // serial
    let (_, _, rest) = der_read(rest)?; // signature algorithm
    let (_, _, rest) = der_read(rest)?; // issuer
    let (_, validity, _) = der_read(rest)?;
    let (t1, b1, rest) = der_read(validity)?;
    let (t2, b2, _) = der_read(rest)?;
    Some((der_time(t1, b1)?, der_time(t2, b2)?))
}

fn fingerprint(der: &[u8]) -> String {
    hex_upper(ring::digest::digest(&ring::digest::SHA256, der).as_ref())
}

/// Returns the certificate and key paths, generating the default identity when needed.
pub fn prepare_tls(state: &Path, cert_path: &str, key_path: &str) -> Result<(PathBuf, PathBuf), String> {
    if cert_path.is_empty() != key_path.is_empty() {
        return Err("--tls-cert and --tls-key must be provided together".into());
    }
    if !cert_path.is_empty() {
        load_pair(Path::new(cert_path), Path::new(key_path))?;
        return Ok((cert_path.into(), key_path.into()));
    }
    let directory = state.join("tls");
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&directory).map_err(|e| e.to_string())?;
    }
    let (cert_path, key_path) = (directory.join("cert.pem"), directory.join("key.pem"));
    match std::fs::metadata(&cert_path) {
        Ok(_) => {
            let (certs, _) = load_pair(&cert_path, &key_path).map_err(|e| format!("cannot load saved TLS identity: {e}"))?;
            let (_, not_after) = cert_validity(&certs[0]).ok_or("cannot parse saved TLS certificate")?;
            if not_after - Time::now().secs > 30 * 24 * 3600 {
                crate::logf!("TLS certificate SHA-256: {}", fingerprint(&certs[0]));
                return Ok((cert_path, key_path));
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    let (cert_pem, key_pem, der) = generate_identity()?;
    atomic_write(&key_path, key_pem.as_bytes(), 0o600).map_err(|e| e.to_string())?;
    atomic_write(&cert_path, cert_pem.as_bytes(), 0o600).map_err(|e| e.to_string())?;
    crate::logf!("Generated self-signed TLS certificate; SHA-256: {}", fingerprint(&der));
    Ok((cert_path, key_path))
}

fn generate_identity() -> Result<(String, String, Vec<u8>), String> {
    use rcgen::{CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose, SanType, SerialNumber};
    let key = KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).map_err(|e| e.to_string())?;
    let mut params = CertificateParams::default();
    params.distinguished_name = rcgen::DistinguishedName::new();
    params.distinguished_name.push(DnType::CommonName, "OpenStick Console");
    params.distinguished_name.push(DnType::OrganizationName, "OpenStick");
    let now = time::OffsetDateTime::now_utc();
    params.not_before = now - time::Duration::days(1);
    params.not_after = now.replace_year(now.year() + 5).unwrap_or(now + time::Duration::days(5 * 365 + 1));
    let mut serial = [0u8; 16];
    crate::util::fill_random(&mut serial);
    serial[0] &= 0x7f;
    params.serial_number = Some(SerialNumber::from_slice(&serial));
    params.is_ca = IsCa::ExplicitNoCa;
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let mut names: Vec<String> = ["localhost", "openstick", "openstick.local"].iter().map(|s| s.to_string()).collect();
    let mut ips: Vec<std::net::IpAddr> = ["127.0.0.1", "::1", "192.168.5.1", "192.168.4.1", "192.168.68.1"].iter().map(|s| s.parse().unwrap()).collect();
    let hostname = crate::util::read_text("/proc/sys/kernel/hostname");
    if !hostname.is_empty() {
        if !hostname.contains('.') {
            names.push(hostname.clone());
            names.push(format!("{hostname}.local"));
        } else {
            names.push(hostname);
        }
    }
    for (_, ip) in crate::hotspot::interface_addrs(None) {
        ips.push(ip);
    }
    let mut sans = Vec::new();
    for n in names {
        if let Ok(ia5) = n.as_str().try_into() {
            sans.push(SanType::DnsName(ia5));
        }
    }
    for ip in ips {
        sans.push(SanType::IpAddress(ip));
    }
    params.subject_alt_names = sans;
    let cert = params.self_signed(&key).map_err(|e| e.to_string())?;
    Ok((cert.pem(), key.serialize_pem(), cert.der().to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// TLS handshake of a client that trusts only `cert`, for the given server name.
    async fn handshake(cert: &Path, key: &Path, host: &str) -> Result<(), String> {
        let config = server_config(cert, key)?;
        let acceptor = tokio_rustls::TlsAcceptor::from(config);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (tcp, _) = listener.accept().await.unwrap();
            if let Ok(mut tls) = acceptor.accept(tcp).await {
                let _ = tls.write_all(b"secure").await;
                let _ = tls.shutdown().await;
            }
        });
        let (certs, _) = load_pair(cert, key)?;
        let mut roots = rustls::RootCertStore::empty();
        roots.add(certs[0].clone()).map_err(|e| e.to_string())?;
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let client = rustls::ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions().unwrap().with_root_certificates(roots).with_no_client_auth();
        let connector = tokio_rustls::TlsConnector::from(Arc::new(client));
        let tcp = tokio::net::TcpStream::connect(addr).await.unwrap();
        let name = rustls::pki_types::ServerName::try_from(host.to_string()).unwrap();
        let result = async {
            let mut tls = connector.connect(name, tcp).await.map_err(|e| e.to_string())?;
            let mut body = String::new();
            let _ = tls.read_to_string(&mut body).await;
            Ok::<_, String>(body)
        }
        .await;
        server.abort();
        result.map(|b| assert_eq!(b, "secure"))
    }

    #[tokio::test]
    async fn self_signed_tls_identity() {
        let state = tempfile::tempdir().unwrap();
        let (cert, key) = prepare_tls(state.path(), "", "").unwrap();
        let initial = std::fs::read(&cert).unwrap();
        let initial_key = std::fs::read(&key).unwrap();
        let (certs, _) = load_pair(&cert, &key).unwrap();
        let (not_before, not_after) = cert_validity(&certs[0]).unwrap();
        assert!(not_before <= Time::now().secs && not_after - Time::now().secs >= 365 * 24 * 3600, "certificate validity is incorrect");
        for host in ["localhost", "openstick.local", "127.0.0.1", "::1", "192.168.5.1", "192.168.4.1", "192.168.68.1"] {
            handshake(&cert, &key, host).await.unwrap_or_else(|e| panic!("missing certificate SAN for {host}: {e}"));
        }
        assert!(handshake(&cert, &key, "evil.example").await.is_err(), "certificate accepted for an unrelated name");
        for path in [&cert, &key] {
            let mode = std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(path).unwrap().permissions()) & 0o777;
            assert_eq!(mode, 0o600, "TLS identity has unsafe permissions");
        }
        prepare_tls(state.path(), "", "").unwrap();
        assert!(initial == std::fs::read(&cert).unwrap() && initial_key == std::fs::read(&key).unwrap(), "TLS identity changed on restart");
        prepare_tls(state.path(), cert.to_str().unwrap(), key.to_str().unwrap()).expect("custom TLS identity rejected");
    }

    #[test]
    fn rejects_partial_or_corrupt_identity() {
        let state = tempfile::tempdir().unwrap();
        assert!(prepare_tls(state.path(), "cert.pem", "").is_err(), "accepted certificate without private key");
        assert!(prepare_tls(state.path(), "", "key.pem").is_err(), "accepted private key without certificate");
        let (cert, _) = prepare_tls(state.path(), "", "").unwrap();
        std::fs::write(&cert, "corrupt").unwrap();
        assert!(prepare_tls(state.path(), "", "").is_err(), "silently overwrote corrupt saved TLS identity");
    }
}
