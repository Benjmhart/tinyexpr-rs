# tinyexpr-rs differential fuzz target

Run the C-oracle differential target on the checked-in seed corpus and dictionary:
cargo +nightly fuzz run differential ../../../corpora/tinyexpr-rs/seeds -- -dict=../../../corpora/tinyexpr-rs/tinyexpr-rs.dict

Run it from this `fuzz/` directory. The seed corpus and dictionary are not in this repository: the paths above assume
a `corpora/tinyexpr-rs/` checkout three levels up; point them at wherever yours lives, or drop them to start from an empty corpus.
