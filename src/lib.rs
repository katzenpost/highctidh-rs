//! CTIDH, binding the highctidh C library that hpqc's Go `ctidh511`,
//! `ctidh512`, `ctidh1024` and `ctidh2048` packages use, with Go's key and
//! secret encodings.
//!
//! Each field size is a module of the same shape. A public key is the
//! Montgomery coefficient of a supersingular curve, as little-endian 64-bit
//! limbs; a private key is the signed exponents, one byte each. The shared
//! secret is the public key the group action reaches, so it is as long as a
//! public key. CTIDH-1024 is always built and its items are re-exported at
//! the top level; the other sizes come with the `ctidh511`, `ctidh512` and
//! `ctidh2048` features.

#![no_std]

extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

use subtle::ConstantTimeEq;

#[macro_use]
mod ctidh;

#[cfg(feature = "ctidh511")]
pub mod ctidh511 {
    //! CTIDH-511.
    ctidh!("ctidh511", "highctidh_511_", 64, 74);
}

#[cfg(feature = "ctidh512")]
pub mod ctidh512 {
    //! CTIDH-512.
    ctidh!("ctidh512", "highctidh_512_", 64, 74);
}

pub mod ctidh1024 {
    //! CTIDH-1024.
    ctidh!("ctidh1024", "highctidh_1024_", 128, 130);
}

#[cfg(feature = "ctidh2048")]
pub mod ctidh2048 {
    //! CTIDH-2048.
    ctidh!("ctidh2048", "highctidh_2048_", 256, 231);
}

pub use ctidh1024::{PRIVATE_KEY_SIZE, PUBLIC_KEY_SIZE, PrivateKey, PublicKey, SHARED_SECRET_SIZE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidLength {
        expected: usize,
        actual: usize,
    },
    InvalidKey,
    /// The group action reached the base curve, the all-zero secret.
    LowOrderPoint,
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Error::InvalidLength { expected, actual } => {
                write!(f, "invalid length: expected {expected}, got {actual}")
            }
            Error::InvalidKey => f.write_str("invalid key"),
            Error::LowOrderPoint => f.write_str("low order point"),
        }
    }
}

impl core::error::Error for Error {}

pub type Result<T> = core::result::Result<T, Error>;

fn check_len(bytes: &[u8], expected: usize) -> Result<()> {
    if bytes.len() == expected {
        Ok(())
    } else {
        Err(Error::InvalidLength {
            expected,
            actual: bytes.len(),
        })
    }
}

fn ct_is_zero(bytes: &[u8]) -> bool {
    bytes.iter().fold(0, |acc, b| acc | b).ct_eq(&0).into()
}
