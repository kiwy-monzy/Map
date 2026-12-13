<?php

use App\Http\Controllers\Bolt\BoltAuthController;
use App\Http\Controllers\Bolt\BoltRideController;
use App\Http\Controllers\CatalogController;
use App\Http\Controllers\FarasController;
use App\Http\Controllers\FleetController;
use App\Http\Controllers\GeoController;
use App\Http\Controllers\NapaController;
use App\Http\Controllers\SgrController;
use App\Http\Controllers\TilesController;
use App\Http\Controllers\WazeController;
use Illuminate\Support\Facades\Route;

/*
|--------------------------------------------------------------------------
| Map API — every map data service of the Map workspace, by category
|--------------------------------------------------------------------------
|
| One API organised in explicit categories: catalog metadata, fleet
| tracking, XYZ tiles (served for real), NAPA addresses, Faras fares,
| Waze roads, SGR railway (live TRC proxy), geo utilities — plus the
| second API surface (bolt auth) mounted at /api/bolt/*.
|
| The categorized catalog in App\Services\MapCatalog mirrors this file;
| GET /api/categories renders it, and `php artisan map:verify` walks it.
|
*/

// ---- Catalog & Metadata ------------------------------------------------
Route::get('/', [CatalogController::class, 'index']);
Route::get('/health', [CatalogController::class, 'health']);
Route::get('/categories', [CatalogController::class, 'categories']);
Route::get('/services', [CatalogController::class, 'services']);
Route::get('/providers', [CatalogController::class, 'providers']);

// ---- Fleet Tracking ----------------------------------------------------
Route::get('/fleet', [FleetController::class, 'index']);
Route::get('/fleet/summary', [FleetController::class, 'summary']);
Route::get('/fleet/bolt', [FleetController::class, 'bolt']);
Route::get('/fleet/marine', [FleetController::class, 'marine']);
Route::get('/fleet/flight', [FleetController::class, 'flight']);

// ---- Map Tiles (real XYZ proxy) ----------------------------------------
Route::get('/tiles', [TilesController::class, 'index']);
Route::get('/tiles/serve/{provider}/{z}/{x}/{y}', [TilesController::class, 'serve'])
    ->whereNumber(['z', 'x', 'y']);

// ---- NAPA Addresses ----------------------------------------------------
Route::get('/napa/regions', [NapaController::class, 'regions']);
Route::get('/napa/regions/{code}', [NapaController::class, 'region'])
    ->where('code', '[A-Za-z]{2}\d{2}');
Route::get('/napa/search', [NapaController::class, 'search']);
Route::get('/napa/levels', [NapaController::class, 'levels']);

// ---- Faras Fares -------------------------------------------------------
Route::get('/faras/services', [FarasController::class, 'services']);
Route::get('/faras/fares', [FarasController::class, 'fares']);
Route::get('/faras/estimate', [FarasController::class, 'estimate']);

// ---- Waze Roads --------------------------------------------------------
Route::get('/waze/roads', [WazeController::class, 'roads']);
Route::get('/waze/features', [WazeController::class, 'features']);

// ---- SGR Railway (live TRC proxy) --------------------------------------
Route::get('/sgr/stations', [SgrController::class, 'stations']);
Route::get('/sgr/trips', [SgrController::class, 'trips']);
Route::get('/sgr/route', [SgrController::class, 'route']);
Route::get('/sgr/price', [SgrController::class, 'price']);

// ---- Geo Utilities -----------------------------------------------------
Route::get('/geo/landmarks', [GeoController::class, 'landmarks']);
Route::get('/geo/search', [GeoController::class, 'search']);
Route::get('/geo/distance', [GeoController::class, 'distance']);

// ---- Bolt Auth — the second API, mounted at /api/bolt -------------------
Route::prefix('bolt')->group(function () {
    Route::get('/', [BoltAuthController::class, 'index']);
    Route::get('/health', [BoltAuthController::class, 'health']);
    Route::get('/services', [BoltAuthController::class, 'services']);

    Route::post('/auth/start-verification', [BoltAuthController::class, 'startVerification']);
    Route::post('/auth/confirm-verification', [BoltAuthController::class, 'confirmVerification']);
    Route::get('/auth/me', [BoltAuthController::class, 'me']);
    Route::get('/auth/session', [BoltAuthController::class, 'session']);
    Route::post('/auth/logout', [BoltAuthController::class, 'logout']);

    Route::get('/rides/categories', [BoltRideController::class, 'categories']);
    Route::get('/rides/active', [BoltRideController::class, 'active']);
    Route::get('/rides/history', [BoltRideController::class, 'history']);
});

// Everything else under /api answers with the same JSON envelope.
Route::fallback(function () {
    return response()->json([
        'error' => 'not found',
        'hint' => 'GET /api for the index, GET /api/categories for every endpoint by category',
    ], 404);
});
