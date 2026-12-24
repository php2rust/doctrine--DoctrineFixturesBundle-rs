//! `DoctrineFixturesExtension`: loads the services of the bundle.
//!
//! Upstream: doctrine/doctrine-fixtures-bundle src/DependencyInjection/DoctrineFixturesExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "the file locator is shared by the loader (Arc)"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::FileLocator;
use symfony_config::loader::LoaderInterface as _;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::extension::extension_trait::with_shared;
use symfony_dependency_injection::loader::{PhpFileLoader, from_config_error};
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::compiler_pass::FixturesCompilerPass;
use crate::config::{CONFIG_DIR, services_file};
use crate::fixture::ORM_FIXTURE_INTERFACE;

/// `final class DoctrineFixturesExtension extends Extension`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DoctrineFixturesExtension;

impl DoctrineFixturesExtension {
    /// `DoctrineFixturesExtension::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\FixturesBundle\\DependencyInjection\\DoctrineFixturesExtension";
}

impl ExtensionInterface for DoctrineFixturesExtension {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// `load($configs, $container)`.
    fn load(&self, _configs: &[PhpArray], container: &mut ContainerBuilder) -> Result<()> {
        with_shared(container, |shared| {
            let dir = format!("vendor://{CONFIG_DIR}");
            let loader = PhpFileLoader::new(
                shared.clone(),
                Arc::new(FileLocator::new([dir.as_bytes()])),
                None,
                false,
            );
            let (path, file) = services_file();
            loader.register(&path, file);
            loader
                .load(&Value::from("services.php"), None)
                .map(|_| ())
                .map_err(|e| from_config_error(&e))
        })?;

        container
            .register_for_autoconfiguration(ORM_FIXTURE_INTERFACE)
            .add_tag(FixturesCompilerPass::FIXTURE_TAG, PhpArray::new());
        Ok(())
    }

    /// `getAlias()`, by the naming convention.
    fn get_alias(&self) -> String {
        "doctrine_fixtures".to_owned()
    }

    fn is_extension(&self) -> bool {
        true
    }
}
