// How the engine reaches the program that uses it, which decides the file this crate looks
// for, downloads and links.

use std::env;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Linkage {
    /// `libembedded_mongodb_native.so`, which the loader has to find at run time.
    Shared,
    /// `libembedded_mongodb_native.a`, which becomes part of the program.
    Static,
}

impl Linkage {
    /// What the `static` cargo feature asks for.
    pub(crate) fn requested(target: &str, target_os: &str) -> Self {
        if env::var_os("CARGO_FEATURE_STATIC").is_none() {
            return Self::Shared;
        }
        let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
        assert!(
            target_os == "linux" && target_env == "gnu",
            "the `static` feature of embedded-mongodb supports *-linux-gnu targets only, and \
             this build is for `{target}`. Build without it to link the shared library."
        );
        Self::Static
    }

    pub(crate) fn library(self) -> &'static str {
        match self {
            Self::Shared => "libembedded_mongodb_native.so",
            Self::Static => "libembedded_mongodb_native.a",
        }
    }

    pub(crate) fn extension(self) -> &'static str {
        match self {
            Self::Shared => "so",
            Self::Static => "a",
        }
    }
}
