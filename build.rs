//! Builds highctidh's CTIDH from the vendored copy in `highctidh/`,
//! codeberg.org/vula/highctidh v1.0.2026101300, with the flags its cgo
//! binding uses, in its portable C form: CTIDH-1024 always, and CTIDH-511,
//! CTIDH-512 and CTIDH-2048 with their features. Each field size is its own
//! static library, `highctidh<bits>`; the C library prefixes every symbol
//! with `highctidh_<bits>_`, so they link side by side.
//!
//! With the `external` feature or `HIGHCTIDH_LIB_DIR` set it builds nothing
//! and links a highctidh built elsewhere: for each field size the static
//! library `highctidh<bits>` from `HIGHCTIDH_LIB_DIR` (for CTIDH-1024,
//! `HIGHCTIDH_LIB_NAME` if set), or, with only the feature, whatever the
//! final link provides.

fn main() {
    println!("cargo:rerun-if-changed=highctidh");
    println!("cargo:rerun-if-changed=bare-metal");
    println!("cargo:rerun-if-env-changed=HIGHCTIDH_LIB_DIR");
    println!("cargo:rerun-if-env-changed=HIGHCTIDH_LIB_NAME");
    let bits: Vec<&str> = ["511", "512", "1024", "2048"]
        .into_iter()
        .filter(|b| *b == "1024" || std::env::var_os(format!("CARGO_FEATURE_CTIDH{b}")).is_some())
        .collect();
    if let Ok(lib_dir) = std::env::var("HIGHCTIDH_LIB_DIR") {
        println!("cargo:rustc-link-search=native={lib_dir}");
        for b in bits {
            let name = match std::env::var("HIGHCTIDH_LIB_NAME") {
                Ok(name) if b == "1024" => name,
                _ => format!("highctidh{b}"),
            };
            println!("cargo:rustc-link-lib=static={name}");
        }
        return;
    }
    if std::env::var_os("CARGO_FEATURE_EXTERNAL").is_some() {
        return;
    }
    for b in bits {
        compile(b);
    }
}

fn compile(bits: &str) {
    // Without an OS randombytes.c has no RNG to call; the final link must
    // provide highctidh_<bits>_randombytes, as the firmware's component does.
    let bare_metal = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "none");
    let dir = std::path::PathBuf::from(format!("highctidh/ctidh{bits}"));
    // Sorted: read_dir order follows the checkout's directory layout, and the
    // archive's member order (so the final link) must not.
    let mut sources: Vec<_> = std::fs::read_dir(&dir)
        .expect("highctidh sources")
        .map(|entry| entry.expect("highctidh source").path())
        .filter(|path| {
            path.extension().is_some_and(|e| e == "c")
                && !(bare_metal && path.file_name().is_some_and(|n| n == "randombytes.c"))
        })
        .collect();
    sources.sort();
    let mut build = cc::Build::new();
    build.files(&sources);
    if bare_metal {
        // newlib has no <endian.h>.
        build.include("bare-metal");
    }
    build
        .include(&dir)
        .define("BITS", bits)
        .define("CGONUTS", None)
        .define("HIGHCTIDH_PORTABLE", "1")
        .define("GETRANDOM", None)
        .opt_level(2)
        .warnings(false)
        .compile(&format!("highctidh{bits}"));
}
