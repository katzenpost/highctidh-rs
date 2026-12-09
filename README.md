# highctidh-rs

Rust bindings to CTIDH from the highctidh C library, with the key and
shared-secret encodings of hpqc's Go `ctidh511`, `ctidh512`, `ctidh1024` and
`ctidh2048` packages. It is for Rust code that has to exchange CTIDH keys with
[hpqc](https://github.com/katzenpost/hpqc), such as a Rust port of hpqc's NIKE
wrapper.

By default the crate builds a vendored copy of highctidh with `cc`; it offers key
generation, key encoding and validation, the shared secret, and blinding
(the group action on a public key). CTIDH-1024 is always built; CTIDH-511,
CTIDH-512 and CTIDH-2048 come with the `ctidh511`, `ctidh512` and `ctidh2048`
features. It is `no_std` (it needs `alloc`) and builds for bare-metal targets
such as `thumbv7em-none-eabihf`. It is not on crates.io.

## Quick start

You need Rust 1.88 or later and a C compiler. Hosted builds are supported on
Linux, FreeBSD and the other BSDs, and macOS; Windows is not supported.

```toml
[dependencies]
highctidh = { git = "https://github.com/katzenpost/highctidh-rs" }
rand_core = "0.10"
getrandom = { version = "0.4", features = ["sys_rng"] }
```

```rust
use highctidh::{PrivateKey, PublicKey};

fn main() {
    let mut rng = rand_core::UnwrapErr(getrandom::SysRng);
    let alice = PrivateKey::generate(&mut rng);
    let bob = PrivateKey::generate(&mut rng);

    // 128-byte public keys, in the encoding hpqc's Go ctidh1024 uses
    let bob_pk = PublicKey::from_bytes(&bob.public_key().to_bytes()).unwrap();
    let alice_pk = alice.public_key();

    let secret = alice.shared_secret(&bob_pk).unwrap();
    assert_eq!(*secret, *bob.shared_secret(&alice_pk).unwrap());
}
```

The other sizes have the same API in their modules, e.g.
`highctidh::ctidh512::{PrivateKey, PublicKey}`; the top-level names are
`highctidh::ctidh1024`'s.

## Contents

- [`src/lib.rs`](src/lib.rs): a module per field size, and `Error`.
- [`src/ctidh.rs`](src/ctidh.rs): the `PrivateKey` and `PublicKey` of a field size, and its calls into the C library.
- [`build.rs`](build.rs): compiles the C sources of each field size with the flags highctidh's cgo binding uses, in its portable C form.
- [`bare-metal/endian.h`](bare-metal/endian.h): the `<endian.h>` newlib lacks, used when the target has no OS.
- [`highctidh/`](highctidh): the C sources of [codeberg.org/vula/highctidh](https://codeberg.org/vula/highctidh) v1.0.2026101300, `src/ctidh511`, `src/ctidh512`, `src/ctidh1024` and `src/ctidh2048` without their Go and assembly files. `ctidh1024/fiat_p1024.h` adds 64-bit multiply and carry helpers for targets without a 128-bit integer type.
- [`tests/go_vectors.rs`](tests/go_vectors.rs) and `tests/ctidh*.json`: hpqc's Go test vectors.

## Features and other targets

The default `std` feature only turns on `std` in the dependencies; with
`default-features = false` the crate needs only `alloc`. Building for another
target compiles the C for that target, so it needs that target's C compiler
and libc headers, e.g. `gcc-arm-none-eabi` and `libnewlib-arm-none-eabi` for
`thumbv7em-none-eabihf`:

```
cargo build --no-default-features --target thumbv7em-none-eabihf
```

Only CTIDH-1024 is patched for targets without a 128-bit integer type.

Each field size is its own static library, `highctidh<bits>`, and the C library
prefixes all its symbols with `highctidh_<bits>_`, so the sizes link side by
side. On a target without an OS `randombytes.c` is left out, and the final link
must provide `highctidh_<bits>_randombytes(void *, size_t)` for each size.

To link a highctidh built elsewhere instead, such as the T-Deck firmware's
`kq_ctidh` component, set `HIGHCTIDH_LIB_DIR` to the directory holding the
static libraries (`highctidh<bits>` for each size built; for CTIDH-1024,
`HIGHCTIDH_LIB_NAME` if set), or enable the `external` feature to link nothing
and let the final link resolve the `highctidh_<bits>_*` symbols.

## Compatibility

Keys are encoded as hpqc's Go packages encode them; shared secrets are as long
as public keys.

| Size | Public key | Private key |
| --- | --- | --- |
| CTIDH-511 | 64 | 74 |
| CTIDH-512 | 64 | 74 |
| CTIDH-1024 | 128 | 130 |
| CTIDH-2048 | 256 | 231 |

Given the same random bytes, `PrivateKey::generate` returns the same key as
Go's `GenerateKeyPairFromEntropy`. `tests/ctidh<bits>.json` holds the cases of
each size in hpqc's `testvectors/nike/schemes.json`; the crate matches their
keys, shared secrets and blinded keys byte for byte.

## Testing and contributing

```
cargo test --features ctidh511,ctidh512,ctidh2048
cargo test --no-default-features
```

CI runs both and the `thumbv7em-none-eabihf` build above.

Issues and pull requests are welcome on GitHub.

## Licence

Public domain, as is highctidh; see [LICENSE](LICENSE).
