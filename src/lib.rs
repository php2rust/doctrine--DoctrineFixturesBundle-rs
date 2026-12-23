//! Port of `doctrine/doctrine-fixtures-bundle`: see docs/port.md.
//!
//! Upstream: none

pub mod command;
pub mod config;
pub mod dependency_injection;
mod doctrine_fixtures_bundle;
mod fixture;
pub mod loader;
pub mod purger;
pub mod services;

pub use doctrine_fixtures_bundle::DoctrineFixturesBundle;
pub use fixture::{
    FIXTURE_GROUP_INTERFACE, Fixture, FixtureGroupInterface, ORM_FIXTURE_INTERFACE,
    OrmFixtureInterface,
};
