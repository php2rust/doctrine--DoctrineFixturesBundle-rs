//! `ORMPurgerFactoryTest`.
//!
//! Upstream: doctrine/doctrine-fixtures-bundle tests/Purger/ORMPurgerFactoryTest.php

use php2rs_doctrine_data_fixtures::purger::PurgeMode;
use php2rs_doctrine_doctrinefixturesbundle::purger::OrmPurgerFactory;

use crate::mocks::entity_manager;

#[test]
fn testCreateDefault() {
    let purger = OrmPurgerFactory::create(entity_manager(), Vec::new(), false);

    assert_eq!(PurgeMode::Delete, purger.get_purge_mode());
    assert_eq!(purger.excluded(), <[&str; 0]>::default());
}

#[test]
fn testCreateWithExclusions() {
    let purger = OrmPurgerFactory::create(entity_manager(), vec!["tableName".to_owned()], false);

    assert_eq!(PurgeMode::Delete, purger.get_purge_mode());
    assert_eq!(["tableName"], purger.excluded());
}

#[test]
fn testCreateWithTruncate() {
    let purger = OrmPurgerFactory::create(entity_manager(), Vec::new(), true);

    assert_eq!(PurgeMode::Truncate, purger.get_purge_mode());
    assert_eq!(purger.excluded(), <[&str; 0]>::default());
}
