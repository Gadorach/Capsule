//! Iroh endpoints use TLS 1.3 with Ed25519 raw public keys (RFC 7250).
//! Pin the complete SPKI of the expected endpoint, then let rustls check
//! the handshake signature. No DNS, certificate store or session tickets.
use std::sync::Arc;

use crate::account::{AccountKey, PublicKey};
use ed25519_dalek::Signer as _;
use noq_proto::crypto::rustls::QuicClientConfig;
use noq_proto::rustls::{
    self, CertificateError, DigitallySignedStruct, Error, SignatureAlgorithm, SignatureScheme,
    client::{
        AlwaysResolvesClientRawPublicKeys, Resumption,
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    },
    crypto::verify_tls13_signature_with_raw_key,
    pki_types::{CertificateDer, ServerName, SubjectPublicKeyInfoDer, UnixTime, alg_id},
    sign::{CertifiedKey, Signer, SigningKey, public_key_to_spki},
};

// Match the workspace's Iroh tls-ring provider on the handheld.
#[allow(deprecated)]
fn default_provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

pub(crate) fn random(bytes: &mut [u8]) -> Result<(), super::Error> {
    default_provider()
        .secure_random
        .fill(bytes)
        .map_err(|_| super::Error::Configuration)
}

fn spki(key: PublicKey) -> SubjectPublicKeyInfoDer<'static> {
    public_key_to_spki(&alg_id::ED25519, key.as_bytes())
}

#[derive(Debug)]
struct Pin(SubjectPublicKeyInfoDer<'static>);

impl ServerCertVerifier for Pin {
    fn requires_raw_public_keys(&self) -> bool {
        true
    }

    fn verify_server_cert(
        &self,
        peer: &CertificateDer<'_>,
        chain: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        if !chain.is_empty() || peer.as_ref() != self.0.as_ref() {
            return Err(CertificateError::UnknownIssuer.into());
        }
        Ok(ServerCertVerified::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ED25519]
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        _: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature_with_raw_key(
            message,
            &self.0,
            signature,
            &default_provider().signature_verification_algorithms,
        )
    }

    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Err(Error::PeerIncompatible(rustls::PeerIncompatible::Tls12NotOffered))
    }
}

#[derive(Debug, Clone)]
struct Identity(AccountKey);

impl SigningKey for Identity {
    fn algorithm(&self) -> SignatureAlgorithm {
        SignatureAlgorithm::ED25519
    }
    fn choose_scheme(&self, offered: &[SignatureScheme]) -> Option<Box<dyn Signer>> {
        offered
            .contains(&self.scheme())
            .then(|| Box::new(self.clone()) as Box<dyn Signer>)
    }
}

impl Signer for Identity {
    fn scheme(&self) -> SignatureScheme {
        SignatureScheme::ED25519
    }
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, Error> {
        Ok(self.0.signing_key().sign(message).to_bytes().to_vec())
    }
}

pub(super) fn config(
    key: &AccountKey,
    server: PublicKey,
    protocol: &[u8],
) -> Result<QuicClientConfig, super::Error> {
    let cert = CertificateDer::from(spki(key.public()).to_vec());
    let pair = CertifiedKey::new(vec![cert], Arc::new(Identity(key.clone())));
    let resolver = AlwaysResolvesClientRawPublicKeys::new(Arc::new(pair));
    let mut tls = rustls::ClientConfig::builder_with_provider(Arc::new(default_provider()))
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Pin(spki(server))))
        .with_client_cert_resolver(Arc::new(resolver));
    tls.alpn_protocols = vec![protocol.to_vec()];
    tls.enable_sni = false;
    tls.resumption = Resumption::disabled();
    QuicClientConfig::try_from(tls).map_err(|_| super::Error::Configuration)
}
