<?php
// SymfonyFixturesLoader, LoadDataFixturesDoctrineCommand and the compiler
// passes on the oracle's Composer install (scripts/record.sh).
//
// Records:
// - "loader": [fixtures, results]: the classes given to addFixtures(), in
//   order (the first has the tag group "tagged"), and what getFixtures()
//   returns for each of "groups";
// - "command": the name, the description, the help and the options;
// - "runs": the command with an input: the fixtures, the input, the answers
//   (null: not interactive), the status code or the exception, the display;
// - "passes": the definitions after the compiler passes, for tagged services.
//
// Output: tests/data/doctrine_fixtures_bundle.json

namespace Fix;

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
putenv('COLUMNS');
require '/oracle/vendor/autoload.php';
require __DIR__.'/lib/typed.php';

use Doctrine\Bundle\FixturesBundle\Command\LoadDataFixturesDoctrineCommand;
use Doctrine\Bundle\FixturesBundle\DependencyInjection\CompilerPass\FixturesCompilerPass;
use Doctrine\Bundle\FixturesBundle\DependencyInjection\CompilerPass\PurgerFactoryCompilerPass;
use Doctrine\Bundle\FixturesBundle\FixtureGroupInterface;
use Doctrine\Bundle\FixturesBundle\Loader\SymfonyFixturesLoader;
use Doctrine\Bundle\FixturesBundle\ORMFixtureInterface;
use Doctrine\Bundle\FixturesBundle\Purger\ORMPurgerFactory;
use Doctrine\Common\DataFixtures\DependentFixtureInterface;
use Doctrine\Common\DataFixtures\OrderedFixtureInterface;
use Doctrine\DBAL\DriverManager;
use Doctrine\ORM\EntityManager;
use Doctrine\ORM\Mapping\Driver\AttributeDriver;
use Doctrine\ORM\ORMSetup;
use Doctrine\Persistence\ManagerRegistry;
use Doctrine\Persistence\Mapping\Driver\ClassNames;
use Doctrine\Persistence\ObjectManager;
use Symfony\Component\Console\Tester\CommandTester;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Reference;

abstract class Base implements ORMFixtureInterface
{
    public function load(ObjectManager $manager): void
    {
    }
}

class Alone extends Base
{
}

class Grouped extends Base implements FixtureGroupInterface
{
    public static function getGroups(): array
    {
        return ['one', 'two'];
    }
}

class Needs extends Base implements DependentFixtureInterface, FixtureGroupInterface
{
    public function getDependencies(): array
    {
        return [Grouped::class];
    }

    public static function getGroups(): array
    {
        return ['two'];
    }
}

class Deep extends Base implements DependentFixtureInterface
{
    public function getDependencies(): array
    {
        return [Needs::class, Alone::class];
    }
}

class Ordered extends Base implements OrderedFixtureInterface
{
    public function getOrder(): int
    {
        return -1;
    }
}

class Fails extends Base
{
    public function load(ObjectManager $manager): void
    {
        throw new \RuntimeException('No data.');
    }
}

function loader(array $names): SymfonyFixturesLoader
{
    $loader = new SymfonyFixturesLoader();
    $fixtures = [];
    foreach ($names as $i => $name) {
        $class = __NAMESPACE__.'\\'.$name;
        $fixtures[] = ['fixture' => new $class(), 'groups' => 0 === $i ? ['tagged'] : []];
    }
    $loader->addFixtures($fixtures);

    return $loader;
}

function permutations(array $names): iterable
{
    yield [];
    foreach ($names as $i => $name) {
        $rest = $names;
        unset($rest[$i]);
        foreach (permutations($rest) as $permutation) {
            yield [$name, ...$permutation];
        }
    }
}

$groups = [[], ['one'], ['two'], ['tagged'], ['Deep'], ['Needs', 'Ordered'], ['unknown'], ['unknown', 'Alone'], ['']];
$cases = [];
foreach (permutations(['Alone', 'Grouped', 'Needs', 'Deep', 'Ordered']) as $names) {
    try {
        $loader = loader($names);
    } catch (\Throwable $e) {
        $cases[] = [$names, ['throws', $e::class, $e->getMessage()]];
        continue;
    }
    $results = [];
    foreach ($groups as $of) {
        try {
            $results[] = array_map(static fn ($fixture) => (new \ReflectionClass($fixture))->getShortName(), array_values($loader->getFixtures($of)));
        } catch (\Throwable $e) {
            $results[] = ['throws', $e::class, $e->getMessage()];
        }
    }
    $cases[] = [$names, $results];
}

$config = ORMSetup::createAttributeMetadataConfiguration([], true);
$config->setMetadataDriverImpl(new AttributeDriver(new ClassNames([])));
$config->enableNativeLazyObjects(true);
$registry = new class($config) implements ManagerRegistry {
    public function __construct(private $config) {}
    public function getDefaultConnectionName(): string { return ''; }
    public function getConnection(?string $name = null): object { throw new \LogicException(); }
    public function getConnections(): array { return []; }
    public function getConnectionNames(): array { return []; }
    public function getDefaultManagerName(): string { return ''; }
    public function getManager(?string $name = null): ObjectManager
    {
        return new EntityManager(DriverManager::getConnection(['driver' => 'pdo_sqlite', 'memory' => true]), $this->config);
    }
    public function getManagers(): array { return []; }
    public function resetManager(?string $name = null): ObjectManager { throw new \LogicException(); }
    public function getManagerNames(): array { return []; }
    public function getRepository(string $persistentObject, ?string $persistentManagerName = null): \Doctrine\Persistence\ObjectRepository { throw new \LogicException(); }
    public function getManagerForClass(string $class): ?ObjectManager { return null; }
};

$command = static fn (array $names) => new LoadDataFixturesDoctrineCommand(loader($names), $registry, ['default' => new ORMPurgerFactory()]);
$described = $command([]);
$options = [];
foreach ($described->getDefinition()->getOptions() as $option) {
    $options[] = [$option->getName(), $option->getShortcut(), $option->getDescription(), typed_value($option->getDefault()), $option->isValueRequired(), $option->isArray()];
}

$all = ['Deep', 'Needs', 'Alone', 'Grouped'];
$runs = [];
foreach ([
    [$all, [], null],
    [$all, [], ['yes']],
    [$all, [], ['no']],
    [$all, [], ['']],
    [$all, ['--append' => true], ['no']],
    [$all, ['--append' => true], null],
    [$all, ['--dry-run' => true], ['no']],
    [$all, ['--dry-run' => true, '--append' => true], null],
    [$all, ['--group' => ['two']], null],
    [$all, ['--group' => ['Alone', 'one']], null],
    [$all, ['--group' => ['none']], null],
    [$all, ['--group' => ['none', '<info>other</info>']], null],
    [$all, ['--purger' => 'missing'], null],
    [$all, ['--purger' => 'missing', '--dry-run' => true, '--group' => ['Alone']], null],
    [$all, ['--purge-exclusions' => ['users', 'roles']], null],
    [$all, ['--purge-with-truncate' => true], null],
    [$all, ['--em' => 'other'], null],
    [[], [], null],
    [[], ['--append' => true], null],
    [['Alone', 'Fails', 'Grouped'], [], null],
    [['Alone', 'Fails', 'Grouped'], ['--dry-run' => true, '--append' => true], null],
] as [$names, $input, $answers]) {
    $tester = new CommandTester($command($names));
    if (null !== $answers) {
        $tester->setInputs($answers);
    }
    try {
        $outcome = $tester->execute($input, ['interactive' => null !== $answers]);
    } catch (\Throwable $e) {
        $outcome = ['throws', $e::class, $e->getMessage()];
    }
    $runs[] = ['fixtures' => $names, 'input' => typed_value($input), 'answers' => $answers, 'outcome' => $outcome, 'display' => $tester->getDisplay(true)];
}

/** A definition's arguments, with a Reference as "@id". */
$plain = static function (mixed $value) use (&$plain): mixed {
    return $value instanceof Reference ? '@'.$value : (\is_array($value) ? array_map($plain, $value) : $value);
};
$passes = [];
foreach ([
    [FixturesCompilerPass::FIXTURE_TAG, ['a' => [[]], 'b' => [['group' => 'x'], ['group' => 'y'], []], 'c' => [['group' => null]], 'd' => [['group' => 5]]]],
    [FixturesCompilerPass::FIXTURE_TAG, []],
    [PurgerFactoryCompilerPass::PURGER_FACTORY_TAG, ['a' => [['alias' => 'x'], ['alias' => 'y']], 'b' => [['alias' => 'x']], 'c' => [['alias' => 7]]]],
    [PurgerFactoryCompilerPass::PURGER_FACTORY_TAG, ['a' => [['alias' => 'x']], 'b' => [['name' => 'y']]]],
    [PurgerFactoryCompilerPass::PURGER_FACTORY_TAG, []],
] as [$tag, $services]) {
    $container = new ContainerBuilder();
    $container->register('doctrine.fixtures.loader');
    $container->register('doctrine.fixtures_load_command')->setArguments(['p', 'r']);
    foreach ($services as $id => $tags) {
        $definition = $container->register($id);
        foreach ($tags as $attributes) {
            $definition->addTag($tag, $attributes);
        }
    }
    try {
        (new FixturesCompilerPass())->process($container);
        (new PurgerFactoryCompilerPass())->process($container);
        $outcome = typed_value([
            $plain($container->getDefinition('doctrine.fixtures.loader')->getMethodCalls()),
            $plain($container->getDefinition('doctrine.fixtures_load_command')->getArguments()),
        ]);
    } catch (\Throwable $e) {
        $outcome = ['throws', $e::class, $e->getMessage()];
    }
    $passes[] = ['tag' => $tag, 'services' => typed_value($services), 'outcome' => $outcome];
}

echo json_encode([
    'groups' => $groups,
    'loader' => $cases,
    'command' => [$described->getName(), $described->getDescription(), $described->getHelp(), $options],
    'runs' => $runs,
    'passes' => $passes,
], JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
