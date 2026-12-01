use super::fixtures::certificate;
use super::*;

/// 指纹是从证书自己的公钥算出来的：指到别的公钥或读不懂的 DER 都不认。
#[test]
fn a_certificate_carries_the_hash_of_its_own_public_key() {
    let certificate = certificate();
    assert!(certificate.validate());
    let der = certificate.der_bytes().unwrap();
    assert!(!der.is_empty());
    assert_eq!(certificate.spki_sha256_bytes().unwrap().len(), 32);
    assert_eq!(PeerCertificate::from_der(der).unwrap(), certificate);
    let mut forged = certificate.clone();
    forged.spki_sha256 = "00".repeat(32);
    assert!(!forged.validate());
    assert!(PeerCertificate::from_der(b"not a certificate".to_vec()).is_err());
}
