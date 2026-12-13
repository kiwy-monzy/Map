<?php

return [

    /*
    |--------------------------------------------------------------------------
    | Cross-Origin Resource Sharing (CORS)
    |--------------------------------------------------------------------------
    |
    | Any frontend (the map-services dashboard, the BoltRust React app, a
    | local Leaflet page) may call this API straight from the browser.
    |
    */

    'paths' => ['api/*', 'up'],

    'allowed_methods' => ['*'],

    'allowed_origins' => ['*'],

    'allowed_origins_patterns' => [],

    'allowed_headers' => ['*'],

    'exposed_headers' => ['X-Tile-Provider', 'X-Tile-Upstream'],

    'max_age' => 3600,

    'supports_credentials' => false,

];
