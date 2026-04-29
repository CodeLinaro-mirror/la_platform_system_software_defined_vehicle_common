// Copyright (C) 2026 The Android Open Source Project
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Utility functions from libhwtrust around the openssl PKey with minor modifications.

// TODO: b/ - Use lihwtrust directly, and remove this fork.

/// Utility functions around the PKey.
pub mod private_key {
    use anyhow::Context;
    use coset::iana;
    use coset::{CoseSign1, CoseSign1Builder, HeaderBuilder};
    use hwtrust::publickey::{EcKind, PublicKey, SignatureKind};

    use openssl::ecdsa::EcdsaSig;
    use openssl::hash::MessageDigest;
    use openssl::nid::Nid;
    use openssl::pkey::{HasParams, Id, PKey, PKeyRef, Private, Public};
    use openssl::sign::Signer;

    /// Private key used for signing.
    pub struct PrivateKey {
        kind: SignatureKind,
        pkey: PKey<Private>,
    }

    fn iana_algorithm(kind: SignatureKind) -> iana::Algorithm {
        match kind {
            SignatureKind::Ed25519 => iana::Algorithm::EdDSA,
            SignatureKind::Ec(EcKind::P256) => iana::Algorithm::ES256,
            SignatureKind::Ec(EcKind::P384) => iana::Algorithm::ES384,
            SignatureKind::MlDsa65 => iana::Algorithm::ML_DSA_65,
            SignatureKind::MlDsa87 => iana::Algorithm::ML_DSA_87,
        }
    }

    /// Returns the signature algorithm of the key.
    pub fn pkey_kind<T: HasParams>(pkey: &PKeyRef<T>) -> Option<SignatureKind> {
        match pkey.id() {
            Id::ED25519 => Some(SignatureKind::Ed25519),
            Id::EC => pkey_ec_kind(pkey).map(SignatureKind::Ec),
            _ => None,
        }
    }

    fn pkey_ec_kind<T: HasParams>(pkey: &PKeyRef<T>) -> Option<EcKind> {
        match pkey.id() {
            Id::EC => match pkey.ec_key().unwrap().group().curve_name() {
                Some(Nid::X9_62_PRIME256V1) => Some(EcKind::P256),
                Some(Nid::SECP384R1) => Some(EcKind::P384),
                _ => None,
            },
            _ => None,
        }
    }

    fn digest_for_ec(ec: EcKind) -> MessageDigest {
        match ec {
            EcKind::P256 => MessageDigest::sha256(),
            EcKind::P384 => MessageDigest::sha384(),
        }
    }

    fn ec_der_signature_to_cose(kind: EcKind, signature: &[u8]) -> Vec<u8> {
        let coord_len = ec_coord_len(kind).try_into().unwrap();
        let signature = EcdsaSig::from_der(signature).unwrap();
        let mut r = signature.r().to_vec_padded(coord_len).unwrap();
        let mut s = signature.s().to_vec_padded(coord_len).unwrap();
        r.append(&mut s);
        r
    }

    fn ec_coord_len(kind: EcKind) -> usize {
        match kind {
            EcKind::P256 => 32,
            EcKind::P384 => 48,
        }
    }

    /// Gives the public key that matches the private key.
    fn public_from_private(pkey: &PKey<Private>) -> PKey<Public> {
        // It feels like there should be a more direct way to do this but I haven't found it.
        PKey::public_key_from_der(&pkey.public_key_to_der().unwrap()).unwrap()
    }

    impl PrivateKey {
        /// Creates a PrivateKey from a PKey.
        pub fn from_pkey(pkey: PKey<Private>) -> anyhow::Result<Self> {
            let kind = pkey_kind(&pkey).context("unsupported private key")?;
            Ok(Self { kind, pkey })
        }

        /// Returns the internal openssl private key.
        pub fn pkey(&self) -> &PKey<Private> {
            &self.pkey
        }

        /// Creates a PrivateKey from a PEM string.
        pub fn from_pem(pem: &str) -> anyhow::Result<Self> {
            let pkey = PKey::private_key_from_pem(pem.as_bytes())?;
            Self::from_pkey(pkey)
        }

        /// Returns the PublicKey associated with this PrivateKey
        pub fn public_key(&self) -> PublicKey {
            public_from_private(&self.pkey).try_into().unwrap()
        }

        fn kind(&self) -> SignatureKind {
            self.kind
        }

        /// Sign the message using the private key.
        pub fn sign(&self, message: &[u8]) -> anyhow::Result<Vec<u8>> {
            let mut signer = match self.kind {
                SignatureKind::Ed25519 | SignatureKind::MlDsa65 | SignatureKind::MlDsa87 => {
                    Signer::new_without_digest(&self.pkey)?
                }
                SignatureKind::Ec(ec) => Signer::new(digest_for_ec(ec), &self.pkey)?,
            };
            signer.sign_oneshot_to_vec(message).context("signing message")
        }

        /// Create cose signature using the private key.
        pub fn sign_cose_sign1(&self, payload: Vec<u8>) -> CoseSign1 {
            CoseSign1Builder::new()
                .protected(HeaderBuilder::new().algorithm(iana_algorithm(self.kind())).build())
                .payload(payload)
                .create_signature(b"", |m| {
                    let signature = self.sign(m).unwrap();
                    match self.kind() {
                        SignatureKind::Ec(ec) => ec_der_signature_to_cose(ec, &signature),
                        _ => signature,
                    }
                })
                .build()
        }
    }
}
