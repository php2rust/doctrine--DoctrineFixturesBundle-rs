//! Port of doctrine/doctrine-fixtures-bundle's config/services.php: the
//! file is embedded under [`CONFIG_DIR`] (see [`symfony_finder::embedded`])
//! and its Rust port is what the `PhpFileLoader` that loads it runs.
//!
//! Upstream: doctrine/doctrine-fixtures-bundle config/services.php

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};
use symfony_dependency_injection::loader::{ConfigCallable, PhpFile};
use symfony_finder::embedded;

use crate::command::LOAD_DATA_FIXTURES_DOCTRINE_COMMAND;
use crate::dependency_injection::compiler_pass::PurgerFactoryCompilerPass;
use crate::loader::SYMFONY_FIXTURES_LOADER;
use crate::purger::ORM_PURGER_FACTORY;

/// `vendor/doctrine/doctrine-fixtures-bundle/config`, relative to the
/// embedded vendor directory.
pub const CONFIG_DIR: &str = "doctrine/doctrine-fixtures-bundle/config";

/// `services.php`, embedded, with its Rust port, for
/// `PhpFileLoader::register()`.
#[must_use]
pub fn services_file() -> (String, PhpFile) {
    (
        embedded::embed(&format!("{CONFIG_DIR}/services.php"), b""),
        PhpFile::callable(ConfigCallable::new(|arguments| {
            configure(&arguments.configurator)
        })),
    )
}

/// `return static function (ContainerConfigurator $container) { ... }`.
fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("doctrine.fixtures_load_command"),
            Some(LOAD_DATA_FIXTURES_DOCTRINE_COMMAND),
        )?
        .args(php_array![
            service("doctrine.fixtures.provider"),
            service("doctrine"),
        ])?
        .tag(
            "console.command",
            php_array!["command" => "doctrine:fixtures:load"],
        )?;
    services.alias("doctrine.fixtures.provider", "doctrine.fixtures.loader")?;
    services.set(
        Some("doctrine.fixtures.loader"),
        Some(SYMFONY_FIXTURES_LOADER),
    )?;
    services
        .set(
            Some("doctrine.fixtures.purger.orm_purger_factory"),
            Some(ORM_PURGER_FACTORY),
        )?
        .tag(
            PurgerFactoryCompilerPass::PURGER_FACTORY_TAG,
            php_array!["alias" => "default"],
        )?;
    Ok(())
}
