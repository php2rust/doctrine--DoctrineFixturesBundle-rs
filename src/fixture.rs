//! The interfaces of fixture services, and `Fixture`.
//!
//! PHP asks a fixture `instanceof FixtureGroupInterface`; here a fixture
//! answers with [`OrmFixtureInterface::as_group`].
//!
//! Upstream: doctrine/doctrine-fixtures-bundle src/Fixture.php src/FixtureGroupInterface.php src/ORMFixtureInterface.php

use php2rust_doctrine_data_fixtures::{AbstractFixture, FixtureInterface};

/// `ORMFixtureInterface::class`.
pub const ORM_FIXTURE_INTERFACE: &str = "Doctrine\\Bundle\\FixturesBundle\\ORMFixtureInterface";
/// `FixtureGroupInterface::class`.
pub const FIXTURE_GROUP_INTERFACE: &str = "Doctrine\\Bundle\\FixturesBundle\\FixtureGroupInterface";

/// `Doctrine\Bundle\FixturesBundle\Fixture`: base class designed for data
/// fixtures so they don't have to extend and implement different
/// classes/interfaces according to their needs.
///
/// A fixture keeps one as a field, as it does an [`AbstractFixture`].
pub type Fixture = AbstractFixture;

/// `Doctrine\Bundle\FixturesBundle\ORMFixtureInterface`: marks your
/// fixtures that are specifically for the ORM.
pub trait OrmFixtureInterface: FixtureInterface {
    /// `$fixture instanceof FixtureGroupInterface`.
    fn as_group(&self) -> Option<&dyn FixtureGroupInterface> {
        None
    }
}

/// `Doctrine\Bundle\FixturesBundle\FixtureGroupInterface`: should be
/// implemented by classes that have fixtures that are in one or more
/// fixture groups.
pub trait FixtureGroupInterface {
    /// This method must return an array of groups on which the implementing
    /// class belongs to (a static method in PHP).
    fn get_groups(&self) -> Vec<String>;
}
