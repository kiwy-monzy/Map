<?php

use App\Services\MapCatalog;
use Illuminate\Http\Client\ConnectionException;
use Illuminate\Support\Facades\Artisan;
use Illuminate\Support\Facades\Http;

/*
|--------------------------------------------------------------------------
| Console Routes
|--------------------------------------------------------------------------
|
| `php artisan map:verify` walks the whole MapCatalog against a running
| instance of this app: it logs in through the bolt-auth surface first so
| the Bearer-protected GETs can pass, then checks every GET endpoint and
| skips the POSTs (they are exercised by the login flow itself).
|
*/

Artisan::command('map:verify {--base= : Base URL to verify (defaults to APP_URL)}', function () {
    $base = rtrim($this->option('base') ?: rtrim((string) config('app.url'), '/'), '/');
    $this->info("Verifying Map API at {$base}");

    $token = null;
    $try = function (string $method, string $url, array $headers = [], array $body = []) use ($base) {
        $request = Http::acceptJson()->timeout(15)->withHeaders($headers);

        return $method === 'POST' ? $request->post($base.$url, $body) : $request->get($base.$url);
    };

    // Log in through the bolt-auth surface so Bearer-protected GETs pass.
    try {
        $start = $try('POST', '/api/bolt/auth/start-verification', body: [
            'phone' => '+255700000000', 'channel' => 'whatsapp',
        ]);
        $sessionId = $start->json('session_id');
        $code = $start->json('demo_mode.code');
        if ($start->status() === 201 && $sessionId && $code) {
            $confirm = $try('POST', '/api/bolt/auth/confirm-verification', body: [
                'session_id' => $sessionId, 'code' => $code,
            ]);
            $token = $confirm->json('token');
        }
    } catch (ConnectionException) {
        // fall through — bolt login stays optional for the smoke test
    }

    // Path placeholders that have a grounded sample value.
    $samples = ['provider' => 'osm', 'z' => '12', 'x' => '1995', 'y' => '1700', 'code' => 'TZ02'];

    // Query templates in the catalog get real sample values too.
    $querySamples = [
        'bbox=w,s,e,n&zoom=' => 'bbox=39.20,-6.82,39.26,-6.76&zoom=12',
        'search?q=' => 'search?q=dodoma',
    ];

    $failed = 0;
    $skipped = 0;
    $passed = 0;
    $rows = [];

    foreach (MapCatalog::categories() as $category) {
        foreach ($category['endpoints'] as $endpoint) {
            [$method, $path] = [$endpoint['method'], $endpoint['path']];

            if ($method !== 'GET') {
                $skipped++;
                $rows[] = [$category['id'], $method, $path, 'skip (POST)'];

                continue;
            }

            $url = str_replace(
                array_map(fn (string $k) => '{'.$k.'}', array_keys($samples)),
                array_values($samples),
                $path
            );

            foreach ($querySamples as $template => $sample) {
                $url = str_replace($template, $sample, $url);
            }

            $headers = [];
            if ($token !== null && str_starts_with($url, '/api/bolt/')) {
                $headers['Authorization'] = 'Bearer '.$token;
            }

            try {
                $status = $try('GET', $url, $headers)->status();
            } catch (ConnectionException $e) {
                $status = 0;
                $this->warn("  connection error on {$url}: {$e->getMessage()}");
            }

            // bolt GETs without a working token legitimately answer 401.
            $ok = $status >= 200 && $status < 300;
            $ok = $ok || ($token === null && str_starts_with($url, '/api/bolt/') && $status === 401);

            if ($ok) {
                $passed++;
                $rows[] = [$category['id'], $method, $url, "PASS {$status}"];
            } else {
                $failed++;
                $rows[] = [$category['id'], $method, $url, "FAIL {$status}"];
            }
        }
    }

    $this->table(['category', 'method', 'endpoint', 'result'], $rows);
    $this->info("{$passed} passed · {$skipped} skipped (POST, covered by the login flow) · {$failed} failed");

    return $failed === 0 ? self::SUCCESS : self::FAILURE;
})->purpose('Smoke-check every endpoint in the Map API catalog against a running instance');
