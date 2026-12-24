//! Cases recorded from PHP by `oracle/recorders/doctrine_fixtures_bundle.php`.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use doctrine_bundle::services::classes::declare_class;
use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::vectors::decode;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_doctrine_data_fixtures::{
    AbstractLoader as _, DependentFixtureInterface, FixtureInterface, OrderedFixtureInterface,
};
use php2rs_doctrine_doctrinefixturesbundle::command::LoadDataFixturesDoctrineCommand;
use php2rs_doctrine_doctrinefixturesbundle::dependency_injection::compiler_pass::{
    FixturesCompilerPass, PurgerFactoryCompilerPass,
};
use php2rs_doctrine_doctrinefixturesbundle::loader::SymfonyFixturesLoader;
use php2rs_doctrine_doctrinefixturesbundle::purger::{OrmPurgerFactory, PurgerFactory};
use php2rs_doctrine_doctrinefixturesbundle::{
    FixtureGroupInterface, ORM_FIXTURE_INTERFACE, OrmFixtureInterface, services,
};
use php2rs_doctrine_orm::entity_manager_interface::BoxFuture;
use php2rs_doctrine_persistence::ObjectManager;
use rstest::{fixture, rstest};
use serde_json::{Value as Json, json};
use symfony_console::application::SharedCommand;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface as _;
use symfony_dependency_injection::{ContainerBuilder, Reference};

use crate::mocks::{MockManagerRegistry, entity_manager};

const NAMES: [&str; 6] = ["Alone", "Grouped", "Needs", "Deep", "Ordered", "Fails"];

/// The recording, with the fixture classes declared.
#[fixture]
#[once]
fn data() -> Json {
    let mut classes = ClassRegistry::new();
    services::register_classes(&mut classes);
    for name in NAMES {
        let class = format!("Fix\\{name}");
        classes.add_class(ClassMetadata::class(&class).with_interfaces(&[ORM_FIXTURE_INTERFACE]));
        assert!(declare_class(&classes, &class));
    }
    serde_json::from_str(include_str!("data/doctrine_fixtures_bundle.json")).unwrap()
}

/// A fixture class of the recorder, by its short name.
struct Fixture {
    class: String,
}

impl Fixture {
    fn name(&self) -> &str {
        self.class.trim_start_matches("Fix\\")
    }
}

impl FixtureInterface for Fixture {
    fn class(&self) -> &str {
        &self.class
    }

    fn load<'a>(
        &'a self,
        _manager: &'a Arc<dyn ObjectManager>,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        Box::pin(async {
            if self.name() == "Fails" {
                return Err(Thrown::new("RuntimeException", "No data.", 0));
            }
            Ok(())
        })
    }

    fn as_ordered(&self) -> Option<&dyn OrderedFixtureInterface> {
        (self.name() == "Ordered").then_some(self as _)
    }

    fn as_dependent(&self) -> Option<&dyn DependentFixtureInterface> {
        matches!(self.name(), "Needs" | "Deep").then_some(self as _)
    }
}

impl OrderedFixtureInterface for Fixture {
    fn get_order(&self) -> i64 {
        -1
    }
}

impl DependentFixtureInterface for Fixture {
    fn get_dependencies(&self) -> Vec<String> {
        let dependencies: &[&str] = match self.name() {
            "Needs" => &["Fix\\Grouped"],
            _ => &["Fix\\Needs", "Fix\\Alone"],
        };
        dependencies.iter().map(|&class| class.to_owned()).collect()
    }
}

impl OrmFixtureInterface for Fixture {
    fn as_group(&self) -> Option<&dyn FixtureGroupInterface> {
        matches!(self.name(), "Grouped" | "Needs").then_some(self as _)
    }
}

impl FixtureGroupInterface for Fixture {
    fn get_groups(&self) -> Vec<String> {
        let groups: &[&str] = match self.name() {
            "Grouped" => &["one", "two"],
            _ => &["two"],
        };
        groups.iter().map(|&group| group.to_owned()).collect()
    }
}

/// A value that the recorder wrote with `typed_value()`.
fn value(json: &Json) -> Value {
    decode(json).unwrap()
}

fn strings(list: &Json) -> Vec<String> {
    serde_json::from_value(list.clone()).unwrap()
}

/// The loader with the fixtures of `names`; the first has the group of a tag.
fn loader(names: &Json) -> Result<SymfonyFixturesLoader, Thrown> {
    let fixtures = strings(names)
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let class = format!("Fix\\{name}");
            let groups = if i == 0 {
                vec!["tagged".to_owned()]
            } else {
                Vec::new()
            };
            (Arc::new(Fixture { class }) as _, groups)
        })
        .collect();
    let mut loader = SymfonyFixturesLoader::new();
    loader.add_fixtures(fixtures)?;
    Ok(loader)
}

fn throws(class: &str, message: &str) -> Json {
    json!(["throws", class, message])
}

fn thrown(e: &Thrown) -> Json {
    throws(&e.class, &e.message.to_string_lossy())
}

#[rstest]
fn loader_groups(data: &Json) {
    for case in data["loader"].as_array().unwrap() {
        let actual = match loader(&case[0]) {
            Err(e) => thrown(&e),
            Ok(loader) => data["groups"]
                .as_array()
                .unwrap()
                .iter()
                .map(|groups| {
                    let fixtures = loader.get_fixtures_of(&strings(groups));
                    fixtures.map_or_else(
                        |e| thrown(&e),
                        |fixtures| {
                            fixtures
                                .iter()
                                .map(|fixture| fixture.class().trim_start_matches("Fix\\"))
                                .collect()
                        },
                    )
                })
                .collect(),
        };
        assert_eq!(case[1], actual, "{}", case[0]);
    }
}

/// `new LoadDataFixturesDoctrineCommand($loader, $registry, ['default' => ...])`.
fn command(names: &Json) -> SharedCommand {
    let factory: Arc<dyn PurgerFactory> = Arc::new(OrmPurgerFactory);
    let command = LoadDataFixturesDoctrineCommand::command(
        Arc::new(Mutex::new(loader(names).unwrap())),
        MockManagerRegistry::new(&entity_manager()),
        vec![("default".to_owned(), factory)],
    );
    SharedCommand::new(command.unwrap())
}

#[rstest]
fn command_configuration(data: &Json) {
    let command = LoadDataFixturesDoctrineCommand::command(
        Arc::new(Mutex::new(SymfonyFixturesLoader::new())),
        MockManagerRegistry::new(&entity_manager()),
        Vec::new(),
    )
    .unwrap();
    let expected = &data["command"];
    assert_eq!(expected[0].as_str(), command.get_name());
    assert_eq!(expected[1], command.get_description());
    assert_eq!(expected[2], command.get_help());

    let expected = expected[3].as_array().unwrap();
    let options = command.get_definition().get_options();
    assert_eq!(expected.len(), options.len());
    for (expected, option) in expected.iter().zip(options) {
        assert_eq!(expected[0], option.get_name());
        assert_eq!(expected[1].as_str(), option.get_shortcut());
        assert_eq!(expected[2], option.get_description());
        assert_eq!(value(&expected[3]), *option.get_default(), "{expected}");
        assert_eq!(expected[4], option.is_value_required());
        assert_eq!(expected[5], option.is_array());
    }
}

#[rstest]
fn command_runs(data: &Json) {
    for run in data["runs"].as_array().unwrap() {
        let mut tester = CommandTester::new(command(&run["fixtures"]));
        if !run["answers"].is_null() {
            tester.set_inputs(strings(&run["answers"]));
        }
        let result = tester.execute(
            value(&run["input"]).as_array().unwrap().clone(),
            ExecuteOptions {
                interactive: Some(!run["answers"].is_null()),
                ..ExecuteOptions::default()
            },
        );
        let outcome = result.map_or_else(|e| throws(e.class(), e.message()), Json::from);
        assert_eq!(run["outcome"], outcome, "{run}");
        let display = tester.get_display(true).unwrap();
        assert_eq!(run["display"], display, "{run}");
    }
}

/// A definition's arguments, with a reference as `@id`.
fn plain(argument: &Value) -> Value {
    if let Some(reference) = Reference::from_value(argument) {
        return Value::from(format!("@{reference}"));
    }
    let Some(array) = argument.as_array() else {
        return argument.clone();
    };
    let mut result = PhpArray::new();
    for (key, element) in array.iter() {
        result.insert(key.clone(), plain(element));
    }
    Value::Array(result)
}

/// The definitions of the loader and of the command after the passes.
fn process(tag: &str, tagged: &Value) -> symfony_dependency_injection::Result<Value> {
    let mut container = ContainerBuilder::default();
    let loader = container.register("doctrine.fixtures.loader", None)?;
    let command = container.register("doctrine.fixtures_load_command", None)?;
    command.set_arguments(php_value::php_array!["p", "r"]);
    for (id, tags) in tagged.as_array().unwrap().iter() {
        let definition = container.register(
            &id.to_value().to_php_string().unwrap().to_string_lossy(),
            None,
        )?;
        for attributes in tags.as_array().unwrap().values() {
            definition.add_tag(tag, attributes.as_array().unwrap().clone());
        }
    }
    FixturesCompilerPass.process(&mut container)?;
    PurgerFactoryCompilerPass.process(&mut container)?;

    let calls = loader.method_calls();
    Ok(Value::Array(php_value::php_array![
        plain(&Value::Array(calls)),
        plain(&Value::Array(command.arguments()))
    ]))
}

#[rstest]
fn compiler_passes(data: &Json) {
    for pass in data["passes"].as_array().unwrap() {
        let tag = pass["tag"].as_str().unwrap();
        match process(tag, &value(&pass["services"])) {
            Ok(definitions) => assert_eq!(value(&pass["outcome"]), definitions, "{pass}"),
            Err(e) => assert_eq!(pass["outcome"], throws(&e.class(), &e.message()), "{pass}"),
        }
    }
}

/// A fixture without a PHP name: its class is the Rust type.
struct Unnamed;

impl FixtureInterface for Unnamed {
    fn load<'a>(
        &'a self,
        _manager: &'a Arc<dyn ObjectManager>,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        Box::pin(async { Ok(()) })
    }
}

/// docs/differences.md: the short name of a Rust type.
#[test]
fn the_short_name_of_a_rust_type() {
    let mut loader = SymfonyFixturesLoader::new();
    loader.add_fixture(Arc::new(Unnamed)).unwrap();
    let fixtures = loader.get_fixtures_of(&["Unnamed".to_owned()]).unwrap();
    assert_eq!(fixtures.len(), 1);
}

/// docs/differences.md: `add_fixture()` alone does not find the groups.
#[test]
fn add_fixture_alone_has_no_own_groups() {
    let class = "Fix\\Grouped".to_owned();
    let mut loader = SymfonyFixturesLoader::new();
    loader.add_fixture(Arc::new(Fixture { class })).unwrap();
    assert_eq!(
        loader
            .get_fixtures_of(&["Grouped".to_owned()])
            .unwrap()
            .len(),
        1
    );
    assert!(
        loader
            .get_fixtures_of(&["one".to_owned()])
            .unwrap()
            .is_empty()
    );
}
