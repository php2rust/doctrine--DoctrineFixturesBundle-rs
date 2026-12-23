//! `Doctrine\Bundle\FixturesBundle\DependencyInjection\CompilerPass`.
//!
//! Upstream: none

mod fixtures_compiler_pass;
mod purger_factory_compiler_pass;

pub use fixtures_compiler_pass::FixturesCompilerPass;
pub use purger_factory_compiler_pass::PurgerFactoryCompilerPass;
