<?php

use Illuminate\Support\Facades\Route;

// The web root just points at the API index — the whole product surface of
// map-api lives under /api (see routes/api.php).
Route::get('/', function () {
    return redirect('/api');
});
