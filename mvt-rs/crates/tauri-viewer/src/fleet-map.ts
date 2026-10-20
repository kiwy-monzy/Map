import maplibregl from 'maplibre-gl';
import 'maplibre-gl/dist/maplibre-gl.css';
import './fleet-map.css';

type FleetMapOptions = {
    container?: string | HTMLElement;
    serverBase?: string;
    center?: [number, number];
    zoom?: number;
    pitch?: number;
    bearing?: number;
};

declare global {
    interface Window {
        MVT_SERVER_BASE?: string;
    }
}

const DEFAULT_SERVER_BASE = 'http://127.0.0.1:5887';
const CLICK_LAYERS = ['fleet-hulls', 'fleet-points'];
const FLEET_SOURCE_ID = 'fleet';
const fleetTileUrls = new WeakMap<maplibregl.Map, string>();

function trimSlash(value: string): string {
    return value.replace(/\/$/, '');
}

function resolveServerBase(explicit?: string): string {
    if (explicit) return trimSlash(explicit);
    const params = new URLSearchParams(window.location.search);
    const fromQuery = params.get('server');
    if (fromQuery) return trimSlash(fromQuery);
    if (window.MVT_SERVER_BASE) return trimSlash(window.MVT_SERVER_BASE);
    return DEFAULT_SERVER_BASE;
}

function escapeHtml(value: string): string {
    return value.replace(/[&<>"']/g, (char) => ({
        '&': '&amp;',
        '<': '&lt;',
        '>': '&gt;',
        '"': '&quot;',
        "'": '&#39;',
    }[char] || char));
}

function featureLngLat(feature: any, fallback: maplibregl.LngLatLike): maplibregl.LngLatLike {
    const geometry = feature?.geometry;
    if (geometry?.type === 'Point' && Array.isArray(geometry.coordinates)) {
        return geometry.coordinates.slice(0, 2) as [number, number];
    }
    return fallback;
}

function fleetPopupHtml(properties: Record<string, unknown>): string {
    const rows: string[] = [];
    const push = (label: string, value: unknown, suffix = '') => {
        if (value === undefined || value === null || value === '') return;
        rows.push(
            `<tr><td>${escapeHtml(label)}</td><td>${escapeHtml(String(value))}${suffix}</td></tr>`,
        );
    };
    const name = String(properties.name || properties.callsign || properties.id || 'Vehicle');
    const category = String(properties.category || '');
    const subCategory = String(properties.sub_category || '');
    const length = Number(properties.length_m || properties.render_length_m || 0);
    const width = Number(properties.width_m || properties.render_width_m || 0);
    const dimensions = length && width
        ? `${Math.round(length)} m x ${Math.round(width)} m`
        : length
            ? `${Math.round(length)} m`
            : '';

    push('Type', subCategory ? `${category} / ${subCategory}` : category);
    push('Name', properties.name);
    push('Callsign', properties.callsign);
    push('MMSI / ID', properties.id);
    push('Flag', properties.flag);
    push('Destination', properties.destination);
    push('ETA', properties.eta);
    push('Dimensions', dimensions);
    push('Speed', properties.speed_kn, ' kn');
    push('Heading', properties.heading, ' deg');
    push('Ship type', properties.ship_type);
    push('Vehicle type', properties.vehicle_type);
    push('Altitude', properties.altitude_m, ' m');

    return `
        <div class="fleet-popup">
            <div class="fleet-popup__title">${escapeHtml(name)}</div>
            <table>${rows.join('')}</table>
        </div>
    `;
}

function installFleetPopups(map: maplibregl.Map): void {
    const clickHandler = (event: maplibregl.MapLayerMouseEvent) => {
        const feature = event.features?.[0];
        if (!feature) return;
        new maplibregl.Popup({ closeButton: true, maxWidth: '340px' })
            .setLngLat(featureLngLat(feature, event.lngLat))
            .setHTML(fleetPopupHtml(feature.properties || {}))
            .addTo(map);
    };

    for (const layer of CLICK_LAYERS) {
        if (!map.getLayer(layer)) continue;
        map.on('click', layer, clickHandler);
        map.on('mouseenter', layer, () => { map.getCanvas().style.cursor = 'pointer'; });
        map.on('mouseleave', layer, () => { map.getCanvas().style.cursor = ''; });
    }
}

function renderZoom(map: maplibregl.Map): number {
    return Math.max(0, Math.min(18, Math.round(map.getZoom())));
}

function refreshFleetTiles(map: maplibregl.Map, serverBase: string): void {
    const source = map.getSource(FLEET_SOURCE_ID) as {
        reload?: () => void;
        setTiles?: (tiles: string[]) => void;
    } | undefined;
    if (!source) return;
    const bucket = Math.floor(Date.now() / 3000);
    const zoom = renderZoom(map);
    const url = `${serverBase}/services/fleet/tiles/{z}/{x}/{y}.pbf?render_z=${zoom}&t=${bucket}`;
    if (fleetTileUrls.get(map) === url) return;
    fleetTileUrls.set(map, url);
    if (typeof source.setTiles === 'function') {
        source.setTiles([url]);
    } else {
        source.reload?.();
    }
}

export function createFleetMap(options: FleetMapOptions = {}): maplibregl.Map {
    const serverBase = resolveServerBase(options.serverBase);
    const map = new maplibregl.Map({
        container: options.container || 'map',
        style: `${serverBase}/services/fleet/style.json`,
        center: options.center || [39.6, -4.6],
        zoom: options.zoom ?? 7,
        pitch: options.pitch ?? 0,
        bearing: options.bearing ?? 0,
        transformRequest: (url) => {
            if (url.startsWith(serverBase)) {
                return { url, credentials: 'include' };
            }
            return { url };
        },
    });

    map.addControl(new maplibregl.NavigationControl({ visualizePitch: true }), 'top-right');
    map.addControl(new maplibregl.ScaleControl({ unit: 'metric' }), 'bottom-right');

    const refresh = window.setInterval(() => refreshFleetTiles(map, serverBase), 15000);
    map.on('zoomend', () => refreshFleetTiles(map, serverBase));
    map.on('load', () => refreshFleetTiles(map, serverBase));
    map.on('remove', () => window.clearInterval(refresh));

    return map;
}

function bootFleetMapPage(): void {
    const status = document.getElementById('status');
    const map = createFleetMap();

    (window as typeof window & { fleetMap?: maplibregl.Map }).fleetMap = map;
    map.on('load', () => {
        installFleetPopups(map);
        if (status) status.textContent = 'Fleet live: GLB aircraft and marine hulls.';
    });
    map.on('error', (event) => {
        if (event.error?.name === 'AbortError' || event.error?.message === 'AbortError') return;
        if (status) status.textContent = `Map error: ${event.error?.message || event.type}`;
    });
}

if (document.getElementById('fleet-map-page')) {
    bootFleetMapPage();
}
