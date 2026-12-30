// Same tests as the library harness, linked against the already-built catalog.
// This avoids parsing tens of megabytes of card constants again with the tests.
pub use mtgb_sa::*;
#[path="../tests/support/aurora_scope.rs"]
mod aurora_scope;
mod field_tests;
mod mesa_tests;
mod peak_tests;
mod spire_tests;
include!(concat!(env!("MTGB_SA_CARDS"), ".tests"));

#[path="../tests/support/sunf.rs"]
mod sunf;
