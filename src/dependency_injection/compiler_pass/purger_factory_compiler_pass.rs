//! `PurgerFactoryCompilerPass`: gives the tagged purger factories to the
//! command.
//!
//! Upstream: doctrine/doctrine-fixtures-bundle src/DependencyInjection/CompilerPass/PurgerFactoryCompilerPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, ErrorKind, Reference, Result};

/// `final class PurgerFactoryCompilerPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct PurgerFactoryCompilerPass;

impl PurgerFactoryCompilerPass {
    /// `PurgerFactoryCompilerPass::class`.
    pub const CLASS: &'static str = "Doctrine\\Bundle\\FixturesBundle\\DependencyInjection\\CompilerPass\\PurgerFactoryCompilerPass";
    /// `PURGER_FACTORY_TAG`.
    pub const PURGER_FACTORY_TAG: &'static str = "doctrine.fixtures.purger_factory";
}

/// `$tagData['alias']` as an array key; `None` for `null`.
fn alias_key(alias: &Value) -> Option<Key> {
    if alias.is_null() {
        return None;
    }
    alias.to_php_string().map(Key::from)
}

impl CompilerPassInterface for PurgerFactoryCompilerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let definition = container.get_definition("doctrine.fixtures_load_command")?;
        let tagged_services = container.find_tagged_service_ids(Self::PURGER_FACTORY_TAG, false)?;

        let mut purger_factories = PhpArray::new();
        for (service_id, tags) in tagged_services.iter() {
            for tag_data in tags.values().filter_map(Value::as_array) {
                let Some(alias) = tag_data.get(&Key::from("alias")).and_then(alias_key) else {
                    return Err(Error::new(
                        ErrorKind::Other("LogicException".to_owned()),
                        format!("Proxy factory \"{service_id}\" must define an alias"),
                    ));
                };

                purger_factories.insert(alias, Value::from(Reference::new(service_id)));
            }
        }

        definition.set_argument(2, purger_factories);
        Ok(())
    }
}
