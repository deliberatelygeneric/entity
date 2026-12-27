<?php

// php php/bench/bench.php

declare(strict_types=1);

use DeliberatelyGeneric\Entity\EntityId;

require __DIR__ . '/../vendor/autoload.php';

const N = 300_000;
$id = EntityId::generate('user');
$key = EntityId::secret('api_key');
$calls = [
    'nextId' => fn() => EntityId::nextId(),
    'generate' => fn() => EntityId::generate('user'),
    'secret' => fn() => EntityId::secret('api_key'),
    'encode' => fn() => EntityId::encode('user', 260_387_289_985_089_536),
    'parse' => fn() => EntityId::parse($id),
    'parse(secret)' => fn() => EntityId::parse($key),
    'isValid' => fn() => EntityId::isValid($id, 'user'),
];
foreach ($calls as $name => $call) {
    $start = hrtime(true);
    for ($i = 0; $i < N; $i++) {
        $call();
    }
    printf("%-14s %12d ops/sec\n", $name, N / ((hrtime(true) - $start) / 1e9));
}
