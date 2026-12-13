<?php

/*
|--------------------------------------------------------------------------
| Map API service configuration
|--------------------------------------------------------------------------
|
| Every upstream this API talks to lives here so deployments can point the
| categories at their own instances (or at the ones shipped in the
| kiwy-monzy/Map workspace).
|
*/

return [

    'center' => [
        'city' => 'Dar es Salaam',
        'lat' => -6.7779975973957045,
        'lng' => 39.223795739930296,
    ],

    'sgr' => [
        // TRC ticketing API — fleet/sgrtz-rs/src/client.rs + SGR2026 postman_curls.md
        'base_url' => env('TRC_BASE_URL', 'https://sgrticket-api.trc.co.tz/TICIDIS/api/v1'),
        'timeout' => (int) env('TRC_TIMEOUT', 10),
        // The upstream ships an incomplete TLS chain (sgrtz-rs uses verify=False).
        'verify_ssl' => (bool) env('TRC_VERIFY_SSL', false),
    ],

    'tiles' => [
        'max_zoom' => (int) env('TILE_MAX_ZOOM', 19),
        'user_agent' => env('TILE_USER_AGENT', 'kiwy-monzy/Map map-api (+https://github.com/kiwy-monzy/Map)'),
        'timeout' => (int) env('TILE_TIMEOUT', 10),
    ],

    'fleet' => [
        // Positions are a deterministic, time-based simulation grounded in the
        // real pickup coordinates captured in BoltRust/test_curl.rs. Live
        // provider credentials (Bolt / MarineTraffic / FR24) plug into the
        // fleet/ crates; this API then proxies them instead.
        'live' => (bool) env('FLEET_LIVE', false),
    ],

    'bolt_auth' => [
        // Demo verification mode: the code is returned in the start response
        // and 000000 always confirms (mirrors the BoltRust dev sessions).
        'demo' => (bool) env('BOLT_DEMO', true),
        'code_ttl' => (int) env('BOLT_CODE_TTL', 600),
        'token_ttl' => (int) env('BOLT_TOKEN_TTL', 3600),
    ],

];
