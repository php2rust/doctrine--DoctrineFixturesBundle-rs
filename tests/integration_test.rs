//! `IntegrationTest`.
//!
//! Upstream: doctrine/doctrine-fixtures-bundle tests/IntegrationTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_doctrine_data_fixtures::FixtureInterface;
use php2rs_doctrine_doctrinefixturesbundle::command::LOAD_DATA_FIXTURES_DOCTRINE_COMMAND;
use php2rs_doctrine_doctrinefixturesbundle::dependency_injection::compiler_pass::{
    FixturesCompilerPass, PurgerFactoryCompilerPass,
};
use php2rs_doctrine_doctrinefixturesbundle::loader::SYMFONY_FIXTURES_LOADER;
use php2rs_doctrine_doctrinefixturesbundle::services::{fixtures_loader_of, purger_factory_value};
use symfony_console::application::SharedCommand;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::{
    Alias, ContainerBuilder, ContainerInterface, Definition, InvalidBehavior, Result,
};
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;

use crate::fixtures::{
    DEPENDENT_ON_REQUIRED_CONSTRUCTOR_ARGS_FIXTURES, OTHER_FIXTURES,
    REQUIRED_CONSTRUCTOR_ARGS_FIXTURES, WITH_DEEP_DEPENDENCIES_FIXTURES,
    WITH_DEPENDENCIES_FIXTURES,
};
use crate::integration_test_kernel::IntegrationTestKernel;
use crate::mocks::{MockManagerRegistry, MockPurgerFactory, entity_manager};

const FIXTURE_TAG: &str = FixturesCompilerPass::FIXTURE_TAG;
const LOADER: &str = "test.doctrine.fixtures.loader";
const PURGER_FACTORY: &str = "test.doctrine.fixtures.purger.orm_purger_factory";
const COMMAND: &str = "test.doctrine.fixtures_load_command";

/// `$container->get($id)`.
fn get(container: &Arc<dyn ContainerInterface>, id: &str) -> Value {
    container
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

/// `$c->autowire($class)->addTag(FixturesCompilerPass::FIXTURE_TAG)`.
fn autowire(c: &mut ContainerBuilder, class: &str) -> Result<Definition> {
    let definition = c.autowire(class, Some(class))?;
    definition.add_tag(FIXTURE_TAG, PhpArray::new());
    Ok(definition)
}

/// `$c->setAlias('test.doctrine.fixtures.loader', new Alias('doctrine.fixtures.loader', true))`.
fn alias_loader(c: &mut ContainerBuilder) -> Result<()> {
    c.set_alias(LOADER, Alias::new("doctrine.fixtures.loader", true))?;
    Ok(())
}

/// The classes of `$loader->getFixtures($groups)`.
fn get_fixtures(container: &Arc<dyn ContainerInterface>, groups: &[&str]) -> Vec<String> {
    let service = get(container, LOADER);
    assert_eq!(
        service.as_object().unwrap().class(),
        SYMFONY_FIXTURES_LOADER
    );
    let loader = fixtures_loader_of(&service).unwrap();
    let groups: Vec<String> = groups.iter().map(|&group| group.to_owned()).collect();
    let fixtures = loader.lock().unwrap().get_fixtures_of(&groups).unwrap();
    fixtures
        .iter()
        .map(|fixture: &Arc<dyn FixtureInterface>| fixture.class().to_owned())
        .collect()
}

#[test]
fn testFixturesLoader() {
    let container = IntegrationTestKernel::container(|c| {
        autowire(c, OTHER_FIXTURES)?;
        autowire(c, WITH_DEPENDENCIES_FIXTURES)?;
        alias_loader(c)
    });

    assert_eq!(
        get_fixtures(&container, &[]),
        [OTHER_FIXTURES, WITH_DEPENDENCIES_FIXTURES]
    );
}

#[test]
fn testFixturesLoaderWhenFixtureHasDepdencenyThatIsNotYetLoaded() {
    // See https://github.com/doctrine/DoctrineFixturesBundle/issues/215
    let container = IntegrationTestKernel::container(|c| {
        autowire(c, WITH_DEPENDENCIES_FIXTURES)?;
        autowire(c, OTHER_FIXTURES)?;
        alias_loader(c)
    });

    assert_eq!(
        get_fixtures(&container, &[]),
        [OTHER_FIXTURES, WITH_DEPENDENCIES_FIXTURES]
    );
}

#[test]
fn testExceptionIfDependentFixtureNotWired() {
    let container = IntegrationTestKernel::container(|c| {
        autowire(c, DEPENDENT_ON_REQUIRED_CONSTRUCTOR_ARGS_FIXTURES)?;
        alias_loader(c)
    });

    let error = container
        .get(LOADER, InvalidBehavior::Exception)
        .unwrap_err();
    assert_eq!(error.class(), "LogicException");
    assert!(error.message().contains("The \"Doctrine\\Bundle\\FixturesBundle\\Tests\\Fixtures\\FooBundle\\DataFixtures\\RequiredConstructorArgsFixtures\" fixture class is trying to be loaded, but is not available. Make sure this class is defined as a service and tagged with \"doctrine.fixture.orm\"."));
}

#[test]
fn testFixturesLoaderWithGroupsOptionViaInterface() {
    let container = IntegrationTestKernel::container(|c| {
        // has a "staging" group via the getGroups() method
        autowire(c, OTHER_FIXTURES)?;

        // no getGroups() method
        autowire(c, WITH_DEPENDENCIES_FIXTURES)?;
        alias_loader(c)
    });

    assert_eq!(get_fixtures(&container, &["staging"]), [OTHER_FIXTURES]);
}

#[test]
fn testFixturesLoaderWithGroupsOptionViaTag() {
    let container = IntegrationTestKernel::container(|c| {
        // has a "staging" group via the getGroups() method
        c.autowire(OTHER_FIXTURES, Some(OTHER_FIXTURES))?
            .set_autoconfigured(true)
            .add_tag(FIXTURE_TAG, php_array!["group" => "group1"])
            .add_tag(FIXTURE_TAG, php_array!["group" => "group2"]);

        // no getGroups() method
        c.autowire(WITH_DEPENDENCIES_FIXTURES, Some(WITH_DEPENDENCIES_FIXTURES))?
            .add_tag(FIXTURE_TAG, php_array!["group" => "group2"]);
        alias_loader(c)
    });

    assert_eq!(get_fixtures(&container, &["staging"]).len(), 1);
    assert_eq!(get_fixtures(&container, &["group1"]).len(), 1);
    assert_eq!(get_fixtures(&container, &["group2"]).len(), 2);
    assert_eq!(get_fixtures(&container, &["group3"]).len(), 0);
}

#[test]
fn testLoadFixturesViaGroupWithDependenciesNotInGroup() {
    let container = IntegrationTestKernel::container(|c| {
        autowire(c, OTHER_FIXTURES)?;
        autowire(c, WITH_DEPENDENCIES_FIXTURES)?;
        autowire(c, WITH_DEEP_DEPENDENCIES_FIXTURES)?;
        autowire(c, REQUIRED_CONSTRUCTOR_ARGS_FIXTURES)?.set_argument("$fooRequiredArg", "test");
        autowire(c, DEPENDENT_ON_REQUIRED_CONSTRUCTOR_ARGS_FIXTURES)?;
        alias_loader(c)
    });

    assert_eq!(
        get_fixtures(&container, &["groupWithDependencies"]).len(),
        2
    );
    assert_eq!(
        get_fixtures(&container, &["groupWithDeepDependencies"]).len(),
        5
    );
}

#[test]
fn testLoadFixturesViaGroupWithFulfilledDependency() {
    let container = IntegrationTestKernel::container(|c| {
        // has a "staging" group via the getGroups() method
        autowire(c, OTHER_FIXTURES)?;

        // no getGroups() method
        autowire(c, WITH_DEPENDENCIES_FIXTURES)?;
        alias_loader(c)
    });

    assert_eq!(
        get_fixtures(&container, &["fulfilledDependencyGroup"]),
        [OTHER_FIXTURES, WITH_DEPENDENCIES_FIXTURES]
    );
}

#[test]
fn testLoadFixturesByShortName() {
    let container = IntegrationTestKernel::container(|c| {
        // has a "staging" group via the getGroups() method
        autowire(c, OTHER_FIXTURES)?;

        // no getGroups() method
        autowire(c, WITH_DEPENDENCIES_FIXTURES)?;
        alias_loader(c)
    });

    assert_eq!(
        get_fixtures(&container, &["OtherFixtures"]),
        [OTHER_FIXTURES]
    );
}

/// The services of the tests that run the command.
fn command_services(c: &mut ContainerBuilder) -> Result<()> {
    // has a "staging" group via the getGroups() method
    autowire(c, OTHER_FIXTURES)?;

    // no getGroups() method
    autowire(c, WITH_DEPENDENCIES_FIXTURES)?;

    c.get_definition("doctrine")?
        .set_public(true)
        .set_synthetic(true);

    c.set_alias(COMMAND, Alias::new("doctrine.fixtures_load_command", true))?;
    Ok(())
}

/// [`command_services`], with the alias of the default purger factory.
fn default_purger_services(c: &mut ContainerBuilder) -> Result<()> {
    command_services(c)?;
    c.set_alias(
        PURGER_FACTORY,
        Alias::new("doctrine.fixtures.purger.orm_purger_factory", true),
    )?;
    Ok(())
}

/// What the mocks of a command test expect.
struct Expected<'a> {
    em_name: Option<&'a str>,
    excluded: &'a [&'a str],
    purge_with_truncate: bool,
}

/// Sets the mocks, `purger_factory` as the service of that name, runs the
/// command with `input`, and checks the mocks: the display.
fn run_command(
    container: &Arc<dyn ContainerInterface>,
    purger_factory: &str,
    input: PhpArray,
    expected: &Expected<'_>,
) -> String {
    let em = entity_manager();
    let registry = MockManagerRegistry::new(&em);
    container
        .set(
            "doctrine",
            Some(ManagerRegistryObject::value(
                "MockObject_ManagerRegistry",
                &["Doctrine\\Persistence\\ManagerRegistry"],
                registry.clone(),
                Vec::new(),
            )),
        )
        .unwrap();

    let factory = Arc::new(MockPurgerFactory::default());
    container
        .set(
            purger_factory,
            Some(purger_factory_value(
                "MockObject_PurgerFactory",
                factory.clone(),
            )),
        )
        .unwrap();

    let command = SharedCommand::from_value(&get(container, COMMAND)).unwrap();
    assert_eq!(
        php_value::PhpObject::class(&command),
        LOAD_DATA_FIXTURES_DOCTRINE_COMMAND
    );
    let mut tester = CommandTester::new(command);
    tester
        .execute(
            input,
            ExecuteOptions {
                interactive: Some(false),
                ..ExecuteOptions::default()
            },
        )
        .unwrap();

    registry.assert_get_manager_once_with(expected.em_name);
    factory.assert_created_once_with(
        expected.em_name,
        &em,
        expected.excluded,
        expected.purge_with_truncate,
    );
    tester.get_display(false).unwrap()
}

#[test]
fn testRunCommandWithDefaultPurger() {
    let container = IntegrationTestKernel::container(default_purger_services);

    run_command(
        &container,
        PURGER_FACTORY,
        PhpArray::new(),
        &Expected {
            em_name: None,
            excluded: &[],
            purge_with_truncate: false,
        },
    );
}

#[test]
fn testRunCommandWithPurgeExclusions() {
    let container = IntegrationTestKernel::container(default_purger_services);

    run_command(
        &container,
        PURGER_FACTORY,
        php_array!["--purge-exclusions" => php_array!["excluded_table"]],
        &Expected {
            em_name: None,
            excluded: &["excluded_table"],
            purge_with_truncate: false,
        },
    );
}

#[test]
fn testRunCommandWithCustomPurgerAndCustomEntityManager() {
    const TEST_FACTORY: &str = "test.doctrine.fixtures.purger.test_factory";

    let container = IntegrationTestKernel::container(|c| {
        command_services(c)?;
        let definition = Definition::new(None, PhpArray::new());
        definition.set_public(true).set_synthetic(true).add_tag(
            PurgerFactoryCompilerPass::PURGER_FACTORY_TAG,
            php_array!["alias" => "test"],
        );
        c.set_definition(TEST_FACTORY, definition)?;
        Ok(())
    });

    run_command(
        &container,
        TEST_FACTORY,
        php_array!["--purger" => "test", "--em" => "alternative"],
        &Expected {
            em_name: Some("alternative"),
            excluded: &[],
            purge_with_truncate: false,
        },
    );
}

#[test]
fn testRunCommandWithPurgeMode() {
    let container = IntegrationTestKernel::container(default_purger_services);

    run_command(
        &container,
        PURGER_FACTORY,
        php_array!["--purge-with-truncate" => true],
        &Expected {
            em_name: None,
            excluded: &[],
            purge_with_truncate: true,
        },
    );
}

#[test]
fn testRunCommandWithDryRunOption() {
    let container = IntegrationTestKernel::container(default_purger_services);

    let display = run_command(
        &container,
        PURGER_FACTORY,
        php_array!["--dry-run" => true],
        &Expected {
            em_name: None,
            excluded: &[],
            purge_with_truncate: false,
        },
    );
    assert!(display.contains("(dry-run)"));
}
