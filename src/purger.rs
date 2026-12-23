//! `Doctrine\Bundle\FixturesBundle\Purger`.
//!
//! Upstream: doctrine/doctrine-fixtures-bundle src/Purger/PurgerFactory.php src/Purger/ORMPurgerFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "the entity manager and the purger are PHP objects, shared by the command and the executor"
)]

use std::sync::Arc;

use php2rust_doctrine_data_fixtures::purger::{OrmPurger, OrmPurgerInterface, PurgeMode};
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;

/// `PurgerFactory::class`.
pub const PURGER_FACTORY: &str = "Doctrine\\Bundle\\FixturesBundle\\Purger\\PurgerFactory";
/// `ORMPurgerFactory::class`.
pub const ORM_PURGER_FACTORY: &str = "Doctrine\\Bundle\\FixturesBundle\\Purger\\ORMPurgerFactory";

/// `Doctrine\Bundle\FixturesBundle\Purger\PurgerFactory`.
pub trait PurgerFactory: Send + Sync {
    /// The purger for the entity manager `em`, named `em_name`. PHP's
    /// return type is `PurgerInterface`, but the executor of the command
    /// takes an `ORMPurgerInterface` only.
    fn create_for_entity_manager(
        &self,
        em_name: Option<&str>,
        em: Arc<dyn EntityManagerInterface>,
        excluded: Vec<String>,
        purge_with_truncate: bool,
    ) -> Arc<dyn OrmPurgerInterface>;
}

/// `Doctrine\Bundle\FixturesBundle\Purger\ORMPurgerFactory`.
#[derive(Debug, Clone, Copy, Default)]
pub struct OrmPurgerFactory;

impl OrmPurgerFactory {
    /// `createForEntityManager()`, whose return type is `ORMPurger` here.
    #[must_use]
    pub fn create(
        em: Arc<dyn EntityManagerInterface>,
        excluded: Vec<String>,
        purge_with_truncate: bool,
    ) -> OrmPurger {
        let purger = OrmPurger::new(Some(em), excluded);
        purger.set_purge_mode(if purge_with_truncate {
            PurgeMode::Truncate
        } else {
            PurgeMode::Delete
        });
        purger
    }
}

impl PurgerFactory for OrmPurgerFactory {
    fn create_for_entity_manager(
        &self,
        _em_name: Option<&str>,
        em: Arc<dyn EntityManagerInterface>,
        excluded: Vec<String>,
        purge_with_truncate: bool,
    ) -> Arc<dyn OrmPurgerInterface> {
        Arc::new(Self::create(em, excluded, purge_with_truncate))
    }
}
