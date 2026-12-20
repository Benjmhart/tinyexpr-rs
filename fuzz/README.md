# tinyexpr-rs differential fuzz target

Run the C-oracle differential target on the checked-in seed corpus and dictionary:
cargo +nightly fuzz run differential ../../../corpora/tinyexpr-rs/seeds -- -dict=../../../corpora/tinyexpr-rs/tinyexpr-rs.dict
