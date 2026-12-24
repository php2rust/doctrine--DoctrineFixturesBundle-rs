//! `FixturesCompilerPass`: gives the tagged fixtures to the loader.
//!
//! Upstream: doctrine/doctrine-fixtures-bundle src/DependencyInjection/CompilerPass/FixturesCompilerPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `final class FixturesCompilerPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FixturesCompilerPass;

impl FixturesCompilerPass {
    /// `FixturesCompilerPass::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\FixturesBundle\\DependencyInjection\\CompilerPass\\FixturesCompilerPass";
    /// `FIXTURE_TAG`.
    pub const FIXTURE_TAG: &'static str = "doctrine.fixture.orm";
}

impl CompilerPassInterface for FixturesCompilerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let definition = container.get_definition("doctrine.fixtures.loader")?;
        let tagged_services = container.find_tagged_service_ids(Self::FIXTURE_TAG, false)?;

        let fixtures = PhpArray::list(tagged_services.iter().map(|(service_id, tags)| {
            let groups = tags
                .values()
                .filter_map(Value::as_array)
                .filter_map(|tag_data| tag_data.get(&Key::from("group")))
                .filter(|group| !group.is_null())
                .cloned();
            Value::from(php_array![
                "fixture" => Reference::new(service_id),
                "groups" => PhpArray::list(groups),
            ])
        }));

        definition.add_method_call("addFixtures", php_array![fixtures], false)?;
        Ok(())
    }
}
