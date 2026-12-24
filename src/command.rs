//! `LoadDataFixturesDoctrineCommand`: loads data fixtures from bundles.
//!
//! Upstream: doctrine/doctrine-fixtures-bundle src/Command/LoadDataFixturesDoctrineCommand.php

#![expect(
    clippy::disallowed_types,
    reason = "the registry, the entity manager, the fixtures and the purger are PHP objects, shared with the executor"
)]

use std::future::poll_fn;
use std::mem::take;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::Poll;

use doctrine_bundle::command::{DoctrineCommand, block_on};
use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_doctrine_data_fixtures::executor::{AbstractExecutor, DryRunOrmExecutor, OrmExecutor};
use php2rs_doctrine_data_fixtures::purger::{OrmPurgerInterface, PurgerInterface};
use php2rs_doctrine_data_fixtures::{
    DependentFixtureInterface, FixtureInterface, OrderedFixtureInterface, SharedFixtureInterface,
};
use php2rs_doctrine_orm::entity_manager_interface::{
    BoxFuture, EntityManagerInterface, entity_manager_of,
};
use php2rs_doctrine_orm::exception::from_dbal;
use php2rs_doctrine_persistence::{ManagerRegistry, ObjectManager};
use psr_log::{Context, LogLevel, LoggerInterface};
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{self, Shortcut};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use crate::dependency_injection::compiler_pass::PurgerFactoryCompilerPass;
use crate::loader::FixturesProvider;
use crate::purger::{OrmPurgerFactory, PURGER_FACTORY, PurgerFactory};

/// `LoadDataFixturesDoctrineCommand::class`.
pub const LOAD_DATA_FIXTURES_DOCTRINE_COMMAND: &str =
    "Doctrine\\Bundle\\FixturesBundle\\Command\\LoadDataFixturesDoctrineCommand";

const HELP: &str = "The <info>%command.name%</info> command loads data fixtures from your application:

  <info>php %command.full_name%</info>

Fixtures are services that are tagged with <comment>doctrine.fixture.orm</comment>.

If you want to append the fixtures instead of flushing the database first you can use the <comment>--append</comment> option:

  <info>php %command.full_name%</info> <comment>--append</comment>

By default Doctrine Data Fixtures uses DELETE statements to drop the existing rows from the database.
If you want to use a TRUNCATE statement instead you can use the <comment>--purge-with-truncate</comment> flag:

  <info>php %command.full_name%</info> <comment>--purge-with-truncate</comment>

To execute only fixtures that live in a certain group, use:

  <info>php %command.full_name%</info> <comment>--group=group1</comment>

You can also load the fixtures as a <comment>--dry-run</comment>:

  <info>php %command.full_name% --dry-run</info>
";

/// The purger factories by the alias of their tag.
pub type PurgerFactories = Vec<(String, Arc<dyn PurgerFactory>)>;

/// `final class LoadDataFixturesDoctrineCommand extends DoctrineCommand`.
pub struct LoadDataFixturesDoctrineCommand {
    base: DoctrineCommand,
    fixtures_loader: Arc<dyn FixturesProvider>,
    purger_factories: PurgerFactories,
}

impl LoadDataFixturesDoctrineCommand {
    /// `new LoadDataFixturesDoctrineCommand($fixturesLoader, $doctrine,
    /// $purgerFactories)`: the command with this handler.
    ///
    /// # Errors
    ///
    /// The errors of the command's `configure()`.
    pub fn command(
        fixtures_loader: Arc<dyn FixturesProvider>,
        doctrine: Arc<dyn ManagerRegistry>,
        purger_factories: PurgerFactories,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                base: DoctrineCommand::new(doctrine),
                fixtures_loader,
                purger_factories,
            },
            None,
        )
    }
}

/// `(string) $value`, lossy.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// An option of `InputOption::VALUE_REQUIRED`.
fn string_option(input: &Input, name: &str) -> Result<Option<String>> {
    let value = input.get_option(name)?;
    Ok((!value.is_null()).then(|| string(&value)))
}

/// An option of `InputOption::VALUE_IS_ARRAY`.
fn array_option(input: &Input, name: &str) -> Result<Vec<String>> {
    let value = input.get_option(name)?;
    Ok(value
        .as_array()
        .map_or_default(|values| values.values().map(string).collect()))
}

/// The messages of the executor that are not written yet.
///
/// PHP's logger writes to the style; the style belongs to the command
/// here, which writes the messages each time the executor yields.
#[derive(Default)]
struct Messages(Mutex<Vec<String>>);

impl Messages {
    #[expect(
        clippy::disallowed_methods,
        reason = "the lock guards one list: PHP has no locks to poison"
    )]
    fn with<T>(&self, f: impl FnOnce(&mut Vec<String>) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// `new class ($ui) extends AbstractLogger`.
impl LoggerInterface for Messages {
    fn log(&self, _level: LogLevel, message: &str, _context: Context) {
        self.with(|messages| {
            messages.push(format!("  <comment>></comment> <info>{message}</info>"));
        });
    }
}

/// Gives the control back to the caller once.
async fn yield_now() {
    let mut yielded = false;
    poll_fn(|context| {
        if yielded {
            return Poll::Ready(());
        }
        yielded = true;
        context.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

/// A fixture or a purger, which first gives the control back to the
/// command: the message about it is written before it runs.
struct Announced<T: ?Sized>(Arc<T>);

impl FixtureInterface for Announced<dyn FixtureInterface> {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn load<'a>(
        &'a self,
        manager: &'a Arc<dyn ObjectManager>,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        Box::pin(async move {
            yield_now().await;
            self.0.load(manager).await
        })
    }

    fn as_ordered(&self) -> Option<&dyn OrderedFixtureInterface> {
        self.0.as_ordered()
    }

    fn as_dependent(&self) -> Option<&dyn DependentFixtureInterface> {
        self.0.as_dependent()
    }

    fn as_shared(&self) -> Option<&dyn SharedFixtureInterface> {
        self.0.as_shared()
    }
}

impl PurgerInterface for Announced<dyn OrmPurgerInterface> {
    fn purge(&self) -> BoxFuture<'_, Result<(), Thrown>> {
        Box::pin(async move {
            yield_now().await;
            self.0.purge().await
        })
    }
}

impl OrmPurgerInterface for Announced<dyn OrmPurgerInterface> {
    fn set_entity_manager(&self, em: Arc<dyn EntityManagerInterface>) {
        self.0.set_entity_manager(em);
    }
}

/// `$executor->execute($fixtures, $append)`, with the executor's messages
/// written to `ui`.
fn execute(
    ui: &mut SymfonyStyle<'_>,
    mut executor: impl AbstractExecutor,
    fixtures: &[Arc<dyn FixtureInterface>],
    append: bool,
) -> Result<()> {
    let messages = Arc::new(Messages::default());
    executor.set_logger(messages.clone());

    let mut execution = executor.execute(fixtures, append);
    block_on(poll_fn(|context| {
        let result = execution.as_mut().poll(context);
        for message in messages.with(take) {
            if let Err(e) = ui.text(&[&message]) {
                return Poll::Ready(Err(e));
            }
        }
        result.map_err(ConsoleError::Thrown)
    }))
}

impl CommandHandler for LoadDataFixturesDoctrineCommand {
    fn class(&self) -> &str {
        LOAD_DATA_FIXTURES_DOCTRINE_COMMAND
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let array = input_option::VALUE_IS_ARRAY | input_option::VALUE_REQUIRED;
        command
            .set_name("doctrine:fixtures:load")?
            .set_description("Load data fixtures to your database");
        for (name, mode, description, default) in [
            (
                "append",
                input_option::VALUE_NONE,
                "Append the data fixtures instead of deleting all data from the database first.",
                Value::Null,
            ),
            (
                "dry-run",
                input_option::VALUE_NONE,
                "Load the fixtures as a dry run.",
                Value::Null,
            ),
            (
                "group",
                array,
                "Only load fixtures that belong to this group",
                Value::Null,
            ),
            (
                "em",
                input_option::VALUE_REQUIRED,
                "The entity manager to use for this command.",
                Value::Null,
            ),
            (
                "purger",
                input_option::VALUE_REQUIRED,
                "The purger to use for this command",
                Value::from("default"),
            ),
            (
                "purge-exclusions",
                array,
                "List of database tables to ignore while purging",
                Value::Null,
            ),
            (
                "purge-with-truncate",
                input_option::VALUE_NONE,
                "Purge data by using a database-level TRUNCATE statement",
                Value::Null,
            ),
        ] {
            command.add_option(
                name,
                Shortcut::None,
                Some(mode),
                description,
                default,
                SuggestedValues::None,
            )?;
        }
        command.set_help(HELP);
        Ok(())
    }

    fn overrides_execute(&self) -> bool {
        true
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let input = &*input;
        let mut ui = SymfonyStyle::new(input, output)?;

        let em_name = string_option(input, "em")?;
        let manager = self
            .base
            .get_doctrine()
            .get_manager(em_name.as_deref())
            .map_err(ConsoleError::Thrown)?;
        let em = entity_manager_of(manager).ok_or_else(|| {
            ConsoleError::Thrown(Thrown::new(
                "AssertionError",
                "assert($em instanceof EntityManagerInterface)",
                1,
            ))
        })?;

        let dry_run = input.get_option("dry-run")?.is_truthy();
        let append = input.get_option("append")?.is_truthy();
        if !dry_run && !append {
            let database = block_on(em.get_connection().get_database())
                .map_err(|e| ConsoleError::Thrown(from_dbal(&e)))?;
            let question = format!(
                "Careful, database \"{}\" will be purged. Do you want to continue?",
                database.as_ref().map_or_default(string)
            );
            if !ui.confirm(&question, !input.is_interactive())? {
                return Ok(0);
            }
        }

        let groups = array_option(input, "group")?;
        let fixtures = self
            .fixtures_loader
            .get_fixtures(&groups)
            .map_err(ConsoleError::Thrown)?;
        if fixtures.is_empty() {
            let in_groups = if groups.is_empty() {
                String::new()
            } else {
                format!(" in the groups ({})", groups.join(", "))
            };
            let message = format!("Could not find any fixture services to load{in_groups}.");
            ui.error(&[&message])?;

            return Ok(1);
        }

        let purger_name = string_option(input, "purger")?.unwrap_or_default();
        let factory = self
            .purger_factories
            .iter()
            .find(|(alias, _)| *alias == purger_name)
            .map(|(_, factory)| Arc::clone(factory));
        let factory = if let Some(factory) = factory {
            factory
        } else {
            ui.warning(&[&format!(
                    "Could not find purger factory with alias \"{purger_name}\", using default purger. Did you forget to register the {PURGER_FACTORY} implementation with tag \"{}\" and alias \"{purger_name}\"?",
                    PurgerFactoryCompilerPass::PURGER_FACTORY_TAG
                )])?;
            Arc::new(OrmPurgerFactory)
        };

        let purger = factory.create_for_entity_manager(
            em_name.as_deref(),
            Arc::clone(&em),
            array_option(input, "purge-exclusions")?,
            input.get_option("purge-with-truncate")?.is_truthy(),
        );
        let purger: Option<Arc<dyn OrmPurgerInterface>> = Some(Arc::new(Announced(purger)));
        let fixtures: Vec<Arc<dyn FixtureInterface>> = fixtures
            .into_iter()
            .map(|fixture| Arc::new(Announced(fixture)) as _)
            .collect();

        if dry_run {
            ui.text(&["  <comment>(dry-run)</comment>"])?;
            execute(
                &mut ui,
                DryRunOrmExecutor::new(em, purger),
                &fixtures,
                append,
            )?;
        } else {
            execute(&mut ui, OrmExecutor::new(em, purger), &fixtures, append)?;
        }

        Ok(0)
    }
}
