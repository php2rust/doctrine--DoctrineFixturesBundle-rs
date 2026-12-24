//! The integration tests, one binary (Cargo.toml).
//!
//! Upstream: none

#![allow(non_snake_case, reason = "upstream's test names")]
#![allow(
    clippy::disallowed_types,
    reason = "the tests share PHP objects with the code under test"
)]

mod fixtures;
mod integration_test;
mod integration_test_kernel;
mod mocks;
mod vectors;
mod purger {
    mod orm_purger_factory_test;
}
