//! The binding of one field size, instantiated per size by [`ctidh!`].

/// Defines a field size's raw C functions and its key types:
/// `ctidh!(name, symbol prefix, public key size, private key size)`.
macro_rules! ctidh {
    ($name:literal, $prefix:literal, $public_key_size:literal, $private_key_size:literal) => {
        use alloc::{format, string::String, vec::Vec};
        use core::ffi::c_void;

        use rand_core::CryptoRng;
        use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

        use crate::{Error, Result, check_len, ct_is_zero};

        pub const PUBLIC_KEY_SIZE: usize = $public_key_size;
        pub const PRIVATE_KEY_SIZE: usize = $private_key_size;
        pub const SHARED_SECRET_SIZE: usize = PUBLIC_KEY_SIZE;

        #[repr(C)]
        #[derive(Clone, Copy, PartialEq, Eq)]
        struct RawPublicKey([u64; PUBLIC_KEY_SIZE / 8]);

        impl Default for RawPublicKey {
            fn default() -> Self {
                Self([0; PUBLIC_KEY_SIZE / 8])
            }
        }

        #[repr(C)]
        #[derive(Clone, Zeroize)]
        struct RawPrivateKey([i8; PRIVATE_KEY_SIZE]);

        type FillRandom = extern "C" fn(out: *mut c_void, len: usize, ctx: usize);

        unsafe extern "C" {
            #[link_name = concat!($prefix, "csidh")]
            fn csidh(
                out: *mut RawPublicKey,
                input: *const RawPublicKey,
                private_key: *const RawPrivateKey,
            ) -> bool;
            #[link_name = concat!($prefix, "validate")]
            fn validate(input: *const RawPublicKey) -> bool;
            #[link_name = concat!($prefix, "csidh_private_valid")]
            fn csidh_private_valid(private_key: *const RawPrivateKey) -> bool;
            #[link_name = concat!($prefix, "csidh_private_withrng_bytes")]
            fn csidh_private_withrng_bytes(
                private_key: *mut RawPrivateKey,
                ctx: usize,
                fill: FillRandom,
            );
        }

        extern "C" fn fill_from_rng(out: *mut c_void, len: usize, ctx: usize) {
            // SAFETY: `ctx` is the `&mut &mut dyn CryptoRng` that
            // `private_withrng` passes, alive for the whole call, and `out`
            // points to `len` bytes.
            let (rng, out) = unsafe {
                (
                    &mut *(ctx as *mut &mut dyn CryptoRng),
                    core::slice::from_raw_parts_mut(out.cast::<u8>(), len),
                )
            };
            rng.fill_bytes(out);
        }

        /// The group action: `private_key` applied to the curve `input`, or
        /// `None` when `input` is not a valid curve.
        fn group_action(private_key: &RawPrivateKey, input: &RawPublicKey) -> Option<RawPublicKey> {
            let mut out = RawPublicKey::default();
            // SAFETY: all three point to initialized structs of the C layout.
            unsafe { csidh(&mut out, input, private_key) }.then_some(out)
        }

        fn private_withrng(mut rng: &mut dyn CryptoRng) -> RawPrivateKey {
            let mut raw = RawPrivateKey([0; PRIVATE_KEY_SIZE]);
            let ctx = &mut rng as *mut &mut dyn CryptoRng as usize;
            // SAFETY: `fill_from_rng` reads `ctx` back as the pointer it is.
            unsafe { csidh_private_withrng_bytes(&mut raw, ctx, fill_from_rng) };
            raw
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub struct PublicKey(RawPublicKey);

        impl PublicKey {
            /// Accepts only a valid supersingular curve other than the base
            /// curve, as Go does.
            pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
                check_len(bytes, PUBLIC_KEY_SIZE)?;
                let mut raw = RawPublicKey::default();
                for (limb, chunk) in raw.0.iter_mut().zip(bytes.as_chunks::<8>().0) {
                    *limb = u64::from_le_bytes(*chunk);
                }
                // SAFETY: `raw` is an initialized public key.
                if ct_is_zero(bytes) || !unsafe { validate(&raw) } {
                    return Err(Error::InvalidKey);
                }
                Ok(Self(raw))
            }

            pub fn to_bytes(&self) -> Vec<u8> {
                self.0
                    .0
                    .iter()
                    .flat_map(|limb| limb.to_le_bytes())
                    .collect()
            }

            /// The group action of `factor` on this curve, which hpqc's NIKE
            /// calls blinding.
            pub fn blind(&self, factor: &PrivateKey) -> Result<PublicKey> {
                group_action(&factor.0, &self.0)
                    .map(PublicKey)
                    .ok_or(Error::InvalidKey)
            }
        }

        impl core::fmt::Debug for PublicKey {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                let prefix: String = self.to_bytes()[..8]
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect();
                f.debug_tuple(concat!($name, "::PublicKey"))
                    .field(&prefix)
                    .finish()
            }
        }

        /// Zeroed on drop.
        #[derive(Clone, Zeroize, ZeroizeOnDrop)]
        pub struct PrivateKey(RawPrivateKey);

        impl PrivateKey {
            /// Draws the exponents from `rng` the way highctidh's
            /// `csidh_private_withrng_bytes` does, so the same random bytes
            /// give the same key as Go's `GenerateKeyPairFromEntropy`.
            pub fn generate(rng: &mut dyn CryptoRng) -> Self {
                Self(private_withrng(rng))
            }

            /// Rejects exponents outside the key space.
            pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
                check_len(bytes, PRIVATE_KEY_SIZE)?;
                let mut raw = RawPrivateKey([0; PRIVATE_KEY_SIZE]);
                for (e, b) in raw.0.iter_mut().zip(bytes) {
                    *e = *b as i8;
                }
                let key = Self(raw);
                // SAFETY: `key.0` is an initialized private key.
                if !unsafe { csidh_private_valid(&key.0) } {
                    return Err(Error::InvalidKey);
                }
                Ok(key)
            }

            pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
                Zeroizing::new(self.0.0.iter().map(|&e| e as u8).collect())
            }

            pub fn public_key(&self) -> PublicKey {
                PublicKey(
                    group_action(&self.0, &RawPublicKey::default())
                        .expect("the base curve is valid"),
                )
            }

            /// The group action on `public_key`, encoded as a public key, as
            /// Go's `DeriveSecret` returns it.
            pub fn shared_secret(&self, public_key: &PublicKey) -> Result<Zeroizing<Vec<u8>>> {
                let curve = group_action(&self.0, &public_key.0).ok_or(Error::InvalidKey)?;
                let secret = Zeroizing::new(PublicKey(curve).to_bytes());
                if ct_is_zero(&secret) {
                    return Err(Error::LowOrderPoint);
                }
                Ok(secret)
            }
        }

        impl core::fmt::Debug for PrivateKey {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.debug_struct(concat!($name, "::PrivateKey"))
                    .finish_non_exhaustive()
            }
        }

        #[cfg(test)]
        mod tests {
            use super::*;

            #[test]
            fn round_trip_and_agreement() {
                let mut rng = rand_core::UnwrapErr(getrandom::SysRng);
                let alice = PrivateKey::generate(&mut rng);
                let bob = PrivateKey::generate(&mut rng);
                let alice_pk = PublicKey::from_bytes(&alice.public_key().to_bytes()).unwrap();
                let bob_pk = PublicKey::from_bytes(&bob.public_key().to_bytes()).unwrap();
                assert_eq!(
                    *PrivateKey::from_bytes(&alice.to_bytes())
                        .unwrap()
                        .to_bytes(),
                    *alice.to_bytes()
                );
                assert_eq!(
                    *alice.shared_secret(&bob_pk).unwrap(),
                    *bob.shared_secret(&alice_pk).unwrap()
                );
            }

            #[test]
            fn rejects_base_curve_and_invalid_keys() {
                let zero = [0; PUBLIC_KEY_SIZE];
                assert_eq!(PublicKey::from_bytes(&zero), Err(Error::InvalidKey));
                assert_eq!(
                    PublicKey::from_bytes(&[1; PUBLIC_KEY_SIZE]),
                    Err(Error::InvalidKey)
                );
                assert_eq!(
                    PublicKey::from_bytes(&zero[1..]),
                    Err(Error::InvalidLength {
                        expected: PUBLIC_KEY_SIZE,
                        actual: PUBLIC_KEY_SIZE - 1
                    })
                );
                assert!(matches!(
                    PrivateKey::from_bytes(&[127; PRIVATE_KEY_SIZE]),
                    Err(Error::InvalidKey)
                ));
            }
        }
    };
}
