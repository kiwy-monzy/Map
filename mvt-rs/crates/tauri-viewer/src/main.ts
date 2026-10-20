// MVT-RS Viewer — TypeScript + Vite + MapLibre GL.
//
// Architecture:
//   • Server-side style: GET /services/styles/auto/all.json builds a complete
//     MapLibre style with every catalog layer + OSM extract + sprite/glyph
//     refs (roads black with width-by-class). We mount it as the initial map
//     style and toggle visibility per-layer via setLayoutProperty.
//   • Layer toggles: maplibre-gl-layers-control reads the layer list and shows
//     a checkbox UI in the bottom-left. Legends are fetched server-side from
//     /services/legends/ (the maplibre-legend Rust crate renders SVGs).
//   • Tanzania OSM panel: bespoke admin-tree sidebar — domain-specific, not
//     handled by a generic library.
//
// Note about maplibre-gl-layers-control: the package isn't on npm and is
// imported via a git dependency in package.json. Its types come from its own
// d.ts files. If it fails to load (e.g. first install), we degrade gracefully
// to a minimal fallback toggle panel.

import maplibregl, { Map as MlMap } from 'maplibre-gl';
import 'maplibre-gl/dist/maplibre-gl.css';
import { Fleet3DLayer } from './fleet-3d';

import type {
    Layer,
    RasterProvider,
    OsmBundle,
    OsmTreeNode,
    GeomKind,
    FleetPayload,
    FleetVehicle,
} from './types';

// ─────────────────────────── Constants ───────────────────────────

const PALETTE = [
    '#4ade80', '#60a5fa', '#f472b6', '#facc15', '#fb923c',
    '#a78bfa', '#34d399', '#f87171', '#22d3ee', '#e879f9',
    '#fde047', '#93c5fd', '#fda4af', '#86efac', '#fdba74',
];

const PROVIDER_LABELS: Record<string, string> = {
    osm: 'OpenStreetMap',
    openseamap: 'OpenSeaMap (seamarks)',
    gebco_depth: 'GEBCO 2021 (sea depth)',
    carto_light: 'Carto Light',
    carto_dark: 'Carto Dark',
    esri_satellite: 'Esri World Imagery',
    opentopomap: 'OpenTopoMap',
    google_streets: 'Google Streets',
    google_satellite: 'Google Satellite',
    google_hybrid: 'Google Hybrid',
    google_terrain: 'Google Terrain',
};

// Fallback for old servers that didn't send `is_overlay`. New servers carry
// the flag per provider so admin-added overlays just work.
const FALLBACK_OVERLAY_NAMES = new Set<string>(['openseamap', 'gebco_depth']);

function isOverlay(p: RasterProvider): boolean {
    if (typeof p.is_overlay === 'boolean') return p.is_overlay;
    return FALLBACK_OVERLAY_NAMES.has(p.name);
}

// ─────────────────────────── DOM ───────────────────────────

function getEl<T extends HTMLElement>(id: string): T {
    const el = document.getElementById(id);
    if (!el) throw new Error(`Missing #${id} in DOM`);
    return el as T;
}

const els = {
    serverUrl: getEl<HTMLInputElement>('server-url'),
    reload: getEl<HTMLButtonElement>('reload-catalog'),
    status: getEl<HTMLSpanElement>('status'),
    allOn: getEl<HTMLButtonElement>('toggle-all-on'),
    allOff: getEl<HTMLButtonElement>('toggle-all-off'),
    fit: getEl<HTMLButtonElement>('zoom-to-extent'),
    groups: getEl<HTMLDivElement>('layer-groups'),
    overlayItems: getEl<HTMLDivElement>('raster-overlay-items'),
    basemap: getEl<HTMLSelectElement>('basemap'),
    meta: getEl<HTMLElement>('meta'),
    hover: getEl<HTMLDivElement>('hover'),
    legend: getEl<HTMLDivElement>('legend'),
    legendItems: getEl<HTMLDivElement>('legend-items'),
    legendToggle: getEl<HTMLButtonElement>('legend-toggle'),
    sidebar: getEl<HTMLElement>('sidebar'),
    sidebarToggle: getEl<HTMLButtonElement>('sidebar-toggle'),
    themeBtn: getEl<HTMLButtonElement>('theme-btn'),
    rightPanel: getEl<HTMLElement>('right-panel'),
    rightToggle: getEl<HTMLButtonElement>('right-toggle'),
    cloudsToggle: getEl<HTMLButtonElement>('clouds-toggle'),
    pickBanner: getEl<HTMLDivElement>('pick-banner'),
    pickCancel: getEl<HTMLButtonElement>('pick-cancel'),
    mapEl: getEl<HTMLDivElement>('map'),
    tabMap: getEl<HTMLButtonElement>('tab-map'),
    tabVideo: getEl<HTMLButtonElement>('tab-video'),
    tabRooms: getEl<HTMLButtonElement>('tab-rooms'),
    videoPanel: getEl<HTMLElement>('video-panel'),
    rtcRoom: getEl<HTMLInputElement>('rtc-room'),
    rtcName: getEl<HTMLInputElement>('rtc-name'),
    rtcStart: getEl<HTMLButtonElement>('rtc-start'),
    rtcStop: getEl<HTMLButtonElement>('rtc-stop'),
    rtcStatus: getEl<HTMLSpanElement>('rtc-status'),
    videoGrid: getEl<HTMLDivElement>('video-grid'),
    roomsPanel: getEl<HTMLElement>('rooms-panel'),
    roomsStatus: getEl<HTMLSpanElement>('rooms-status'),
    roomsRefresh: getEl<HTMLButtonElement>('rooms-refresh'),
    roomsLogout: getEl<HTMLButtonElement>('rooms-logout'),
    roomsLogin: getEl<HTMLFormElement>('rooms-login'),
    roomsEmail: getEl<HTMLInputElement>('rooms-email'),
    roomsPassword: getEl<HTMLInputElement>('rooms-password'),
    roomsGrid: getEl<HTMLDivElement>('rooms-grid'),
};

// ─────────────────────────── Theme ───────────────────────────

type Theme = 'light' | 'dark';
const THEME_KEY = 'mvt-viewer-theme';

function applyTheme(theme: Theme): void {
    document.documentElement.setAttribute('data-theme', theme);
    els.themeBtn.textContent = theme === 'light' ? '☾' : '☀';
    els.themeBtn.title = theme === 'light' ? 'Switch to dark' : 'Switch to light';
}

function initTheme(): Theme {
    // Default light; respect localStorage override; fall back to system preference
    // only if no override is set.
    const stored = localStorage.getItem(THEME_KEY) as Theme | null;
    const theme: Theme = stored ?? 'light';
    applyTheme(theme);
    return theme;
}

let currentTheme: Theme = initTheme();
els.themeBtn.addEventListener('click', () => {
    currentTheme = currentTheme === 'light' ? 'dark' : 'light';
    applyTheme(currentTheme);
    localStorage.setItem(THEME_KEY, currentTheme);
});
els.sidebarToggle.addEventListener('click', () => {
    els.sidebar.classList.toggle('open');
});
els.tabMap.addEventListener('click', () => setActiveTab('map'));
els.tabVideo.addEventListener('click', () => setActiveTab('video'));
els.tabRooms.addEventListener('click', () => {
    setActiveTab('rooms');
    loadRooms().catch(err => showRoomsLogin(err.message));
});
els.rtcStart.addEventListener('click', () => {
    startRtc().catch(err => setRtcStatus(err.message, 'err'));
});
els.rtcStop.addEventListener('click', stopRtc);
els.roomsRefresh.addEventListener('click', () => {
    loadRooms().catch(err => showRoomsLogin(err.message));
});
els.roomsLogout.addEventListener('click', () => {
    localStorage.removeItem(AUTH_TOKEN_KEY);
    showRoomsLogin('Logged out. Login with an admin account to view rooms.');
});
els.roomsLogin.addEventListener('submit', (e) => {
    e.preventDefault();
    loginForRooms().catch(err => showRoomsLogin(err.message));
});

// ─────────────────────────── State ───────────────────────────

interface OsmState {
    tree: OsmTreeNode[];
    selected: OsmTreeNode | null;
}

interface ViewerState {
    map: MlMap | null;
    layers: Layer[];
    visible: Set<string>;          // visible vector layer ids
    providers: RasterProvider[];
    basemap: string;                // selected basemap provider name or '__none__'
    overlays: Set<string>;          // active raster overlay provider names
    osm: OsmState;
    fleet: {
        loaded: boolean;
        enabled: boolean;
        vehicles: FleetVehicle[];
    };
}

const state: ViewerState = {
    map: null,
    layers: [],
    visible: new Set(),
    providers: [],
    basemap: 'osm',
    overlays: new Set(),
    osm: { tree: [], selected: null },
    fleet: { loaded: false, enabled: true, vehicles: [] },
};

function setStatus(text: string, kind: 'ok' | 'busy' | 'err' | '' = '') {
    els.status.textContent = text;
    els.status.className = 'status ' + kind;
}

function serverBase(): string {
    return els.serverUrl.value.trim().replace(/\/$/, '');
}

function requestInit(): RequestInit {
    return { cache: 'no-cache', credentials: 'include' };
}

function mapRequest(url: string): maplibregl.RequestParameters {
    if (url.startsWith(serverBase())) {
        return {
            url,
            credentials: 'include',
        } as maplibregl.RequestParameters;
    }
    return { url };
}

type RtcStatusKind = 'ok' | 'busy' | 'err' | '';
type MainTab = 'map' | 'video' | 'rooms';

const AUTH_TOKEN_KEY = 'mvt-viewer-admin-token';

interface RtcMember {
    conn: string;
    peer: string;
    name: string;
}

interface RtcEnvelope {
    type?: string;
    conn?: string;
    peer?: string;
    room?: string;
    members?: RtcMember[];
    from?: string;
    name?: string;
    data?: RTCSessionDescriptionInit | RTCIceCandidateInit;
    message?: string;
}

interface PeerSlot {
    pc: RTCPeerConnection;
    stream: MediaStream;
    name: string;
}

interface RtcRoomsPayload {
    rooms: Array<{
        room: string;
        members: RtcMember[];
    }>;
    room_count: number;
    member_count: number;
}

const rtc = {
    ws: null as WebSocket | null,
    localStream: null as MediaStream | null,
    conn: '',
    peer: crypto.randomUUID(),
    peers: new Map<string, PeerSlot>(),
    room: '',
    name: '',
};

let activeTab: MainTab = 'map';

function setActiveTab(tab: MainTab): void {
    activeTab = tab;
    const video = tab === 'video';
    const rooms = tab === 'rooms';
    els.tabMap.classList.toggle('active', tab === 'map');
    els.tabVideo.classList.toggle('active', video);
    els.tabRooms.classList.toggle('active', rooms);
    els.tabMap.setAttribute('aria-selected', String(tab === 'map'));
    els.tabVideo.setAttribute('aria-selected', String(video));
    els.tabRooms.setAttribute('aria-selected', String(rooms));
    els.videoPanel.hidden = !video;
    els.roomsPanel.hidden = !rooms;
    els.mapEl.classList.toggle('inactive', tab !== 'map');
    if (tab === 'map') state.map?.resize();
}

function authToken(): string | null {
    return localStorage.getItem(AUTH_TOKEN_KEY);
}

async function protectedJson<T>(path: string): Promise<T> {
    const token = authToken();
    if (!token) throw new Error('Login required.');
    const res = await fetch(`${serverBase()}${path}`, {
        cache: 'no-cache',
        credentials: 'include',
        headers: { Authorization: `Bearer ${token}` },
    });
    if (res.status === 401 || res.status === 403) {
        localStorage.removeItem(AUTH_TOKEN_KEY);
        throw new Error('Login expired or this user is not authorized.');
    }
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    return await res.json() as T;
}

function showRoomsLogin(message: string): void {
    els.roomsLogin.hidden = false;
    els.roomsLogout.hidden = true;
    els.roomsStatus.textContent = message;
    els.roomsGrid.innerHTML =
        '<div class="rooms-empty">Login with an admin account to see active rooms and connected users.</div>';
}

function showRoomsList(payload: RtcRoomsPayload): void {
    els.roomsLogin.hidden = true;
    els.roomsLogout.hidden = false;
    els.roomsStatus.textContent =
        `${payload.room_count || 0} room(s), ${payload.member_count || 0} connected user(s)`;

    const rooms = payload.rooms || [];
    if (rooms.length === 0) {
        els.roomsGrid.innerHTML = '<div class="rooms-empty">No active rooms.</div>';
        return;
    }

    els.roomsGrid.innerHTML = rooms.map(room => `
        <article class="room-card">
            <h2>${escapeHtml(room.room)} <span>${room.members.length} user(s)</span></h2>
            ${room.members.map(member => `
                <div class="room-member">
                    <div class="room-avatar">${escapeHtml((member.name || '?').slice(0, 1).toUpperCase())}</div>
                    <div>
                        <strong>${escapeHtml(member.name || 'guest')}</strong>
                        <code>peer ${escapeHtml(member.peer)} · conn ${escapeHtml(member.conn)}</code>
                    </div>
                </div>
            `).join('')}
        </article>
    `).join('');
}

async function loadRooms(): Promise<void> {
    if (!authToken()) {
        showRoomsLogin('Login with an admin account to view protected room data.');
        return;
    }
    els.roomsStatus.textContent = 'Loading rooms...';
    const payload = await protectedJson<RtcRoomsPayload>('/api/admin/rtc/rooms');
    showRoomsList(payload);
}

async function loginForRooms(): Promise<void> {
    els.roomsStatus.textContent = 'Logging in...';
    const res = await fetch(`${serverBase()}/api/users/login`, {
        method: 'POST',
        cache: 'no-cache',
        credentials: 'include',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
            email: els.roomsEmail.value.trim(),
            password: els.roomsPassword.value,
        }),
    });
    if (!res.ok) throw new Error(`Login failed (HTTP ${res.status}).`);
    const data = await res.json() as { token?: string };
    if (!data.token) throw new Error('Login failed: token missing.');
    localStorage.setItem(AUTH_TOKEN_KEY, data.token);
    els.roomsPassword.value = '';
    await loadRooms();
}

function setRtcStatus(text: string, kind: RtcStatusKind = ''): void {
    els.rtcStatus.textContent = text;
    els.rtcStatus.className = `rtc-status ${kind}`;
}

function signalingUrl(): string {
    const base = new URL(serverBase());
    base.protocol = base.protocol === 'https:' ? 'wss:' : 'ws:';
    base.pathname = '/rtc/ws';
    base.search = new URLSearchParams({
        name: rtc.name,
        peer: rtc.peer,
        room: rtc.room,
    }).toString();
    return base.toString();
}

async function loadIceConfig(): Promise<RTCConfiguration> {
    const res = await fetch(`${serverBase()}/rtc/config`, requestInit());
    if (!res.ok) throw new Error(`ICE config HTTP ${res.status}`);
    return await res.json() as RTCConfiguration;
}

function sendSignal(to: string, data: RTCSessionDescriptionInit | RTCIceCandidateInit): void {
    if (!rtc.ws || rtc.ws.readyState !== WebSocket.OPEN) return;
    rtc.ws.send(JSON.stringify({ type: 'signal', to, data }));
}

function renderVideoTiles(): void {
    els.videoGrid.innerHTML = '';
    if (!rtc.localStream && rtc.peers.size === 0) {
        els.videoGrid.innerHTML =
            '<div class="video-empty">Start a room to test video through the MVT server signaling.</div>';
        return;
    }

    if (rtc.localStream) {
        appendVideoTile('local', rtc.localStream, `${rtc.name || 'You'} (local)`, true);
    }
    for (const [conn, slot] of rtc.peers) {
        appendVideoTile(conn, slot.stream, slot.name || conn.slice(0, 8), false);
    }
}

function appendVideoTile(id: string, stream: MediaStream, label: string, local: boolean): void {
    const tile = document.createElement('div');
    tile.className = `video-tile${local ? ' local' : ''}`;
    tile.dataset.conn = id;

    const video = document.createElement('video');
    video.autoplay = true;
    video.playsInline = true;
    video.muted = local;
    video.srcObject = stream;

    const badge = document.createElement('div');
    badge.className = 'video-label';
    badge.textContent = label;

    tile.appendChild(video);
    tile.appendChild(badge);
    els.videoGrid.appendChild(tile);
}

async function ensurePeer(conn: string, name: string, initiator: boolean): Promise<RTCPeerConnection> {
    const existing = rtc.peers.get(conn);
    if (existing) {
        existing.name = name || existing.name;
        return existing.pc;
    }

    const pc = new RTCPeerConnection(await loadIceConfig());
    const stream = new MediaStream();
    rtc.peers.set(conn, { pc, stream, name });

    rtc.localStream?.getTracks().forEach(track => {
        if (rtc.localStream) pc.addTrack(track, rtc.localStream);
    });

    pc.ontrack = (event) => {
        event.streams[0]?.getTracks().forEach(track => stream.addTrack(track));
        renderVideoTiles();
    };
    pc.onicecandidate = (event) => {
        if (event.candidate) sendSignal(conn, event.candidate.toJSON());
    };
    pc.onconnectionstatechange = () => {
        if (['failed', 'closed', 'disconnected'].includes(pc.connectionState)) {
            removePeer(conn);
        }
    };

    renderVideoTiles();

    if (initiator) {
        const offer = await pc.createOffer();
        await pc.setLocalDescription(offer);
        sendSignal(conn, offer);
    }

    return pc;
}

function removePeer(conn: string): void {
    const slot = rtc.peers.get(conn);
    if (!slot) return;
    slot.pc.close();
    rtc.peers.delete(conn);
    renderVideoTiles();
}

async function handleSignal(from: string, data: RTCSessionDescriptionInit | RTCIceCandidateInit): Promise<void> {
    const pc = await ensurePeer(from, from.slice(0, 8), false);
    if ('type' in data && data.type) {
        await pc.setRemoteDescription(data as RTCSessionDescriptionInit);
        if (data.type === 'offer') {
            const answer = await pc.createAnswer();
            await pc.setLocalDescription(answer);
            sendSignal(from, answer);
        }
        return;
    }
    await pc.addIceCandidate(data as RTCIceCandidateInit);
}

async function handleRtcMessage(raw: string): Promise<void> {
    const msg = JSON.parse(raw) as RtcEnvelope;
    if (msg.type === 'welcome') {
        rtc.conn = msg.conn || '';
        setRtcStatus(`connected as ${rtc.conn.slice(0, 8)}`, 'ok');
        return;
    }
    if (msg.type === 'room') {
        const members = msg.members || [];
        await Promise.all(
            members
                .filter(m => m.conn !== rtc.conn)
                .map(m => ensurePeer(m.conn, m.name, true)),
        );
        setRtcStatus(`${members.length} member(s) in ${msg.room || rtc.room}`, 'ok');
        refreshRoomsIfVisible();
        return;
    }
    if (msg.type === 'peer-joined' && msg.conn) {
        await ensurePeer(msg.conn, msg.name || msg.conn.slice(0, 8), true);
        refreshRoomsIfVisible();
        return;
    }
    if (msg.type === 'peer-left' && msg.conn) {
        removePeer(msg.conn);
        refreshRoomsIfVisible();
        return;
    }
    if (msg.type === 'signal' && msg.from && msg.data) {
        await handleSignal(msg.from, msg.data);
        return;
    }
    if (msg.type === 'error') {
        setRtcStatus(msg.message || 'signaling error', 'err');
    }
}

async function startRtc(): Promise<void> {
    rtc.room = els.rtcRoom.value.trim() || 'mvt-demo';
    rtc.name = els.rtcName.value.trim() || 'Tauri viewer';
    setRtcStatus('starting...', 'busy');
    els.rtcStart.disabled = true;
    try {
        rtc.localStream = await navigator.mediaDevices.getUserMedia({ video: true, audio: true });
        renderVideoTiles();
        rtc.ws = new WebSocket(signalingUrl());
        rtc.ws.onopen = () => setRtcStatus('signaling connected', 'ok');
        rtc.ws.onmessage = event => {
            handleRtcMessage(String(event.data)).catch(err => setRtcStatus(err.message, 'err'));
        };
        rtc.ws.onerror = () => setRtcStatus('signaling socket error', 'err');
        rtc.ws.onclose = () => {
            if (rtc.localStream) setRtcStatus('signaling closed', 'err');
        };
        els.rtcStop.disabled = false;
    } catch (e: any) {
        stopRtc();
        setRtcStatus(e.message || 'could not start video', 'err');
    } finally {
        els.rtcStart.disabled = rtc.localStream !== null;
    }
}

function stopRtc(): void {
    rtc.ws?.close();
    rtc.ws = null;
    for (const conn of Array.from(rtc.peers.keys())) removePeer(conn);
    rtc.localStream?.getTracks().forEach(track => track.stop());
    rtc.localStream = null;
    rtc.conn = '';
    els.rtcStart.disabled = false;
    els.rtcStop.disabled = true;
    setRtcStatus('idle');
    renderVideoTiles();
}

function refreshRoomsIfVisible(): void {
    if (activeTab !== 'rooms' || !authToken()) return;
    loadRooms().catch(err => showRoomsLogin(err.message));
}

function geomKindOf(layer: Layer): GeomKind {
    const g = (layer.geometry || '').toLowerCase();
    if (g === 'circle' || g === 'point' || g === 'points') return 'circle';
    if (g === 'line' || g === 'lines' || g === 'linestring') return 'line';
    if (g === 'fill' || g === 'polygon' || g === 'polygons') return 'fill';
    return 'circle';
}

function providerById(name: string): RasterProvider | undefined {
    return state.providers.find(p => p.name === name);
}

function escapeHtml(s: string): string {
    return String(s).replace(/[&<>"']/g, c => ({
        '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;'
    }[c]!));
}

function providerLabel(p: RasterProvider): string {
    // Server-provided label wins (admin-set), then a built-in friendly name
    // for known config providers, then the raw key.
    return p.label || PROVIDER_LABELS[p.name] || p.name;
}

// ─────────────────────────── Style ID conventions ───────────────────────────

// All vector layer ids in the auto-generated style match a known set. We
// resolve a catalog layer to the style layer ids it owns so we can toggle them.
const styleLayerIdsFor: Record<string, string[]> = {
    mapbox_roads: ['mapbox-roads-casing', 'mapbox-roads'],
    mapbox_buildings: ['mapbox-buildings'],
    airports: ['airports-icon'],
    seaports: ['seaports-icon'],
    railway_stations: ['railway-stations-icon'],
    railways: ['railways-base', 'railways-ties'],
    ferry_routes: ['ferry-routes'],
};

function styleIdsFor(layer: Layer): string[] {
    return styleLayerIdsFor[layer.name] ?? [];
}

// ─────────────────────────── Map init ───────────────────────────

async function initMap(): Promise<void> {
    if (state.map) return;
    const m = new maplibregl.Map({
        container: 'map',
        // The server-side style sets its own center/zoom/pitch/bearing so the
        // 3D extrusions land visible by default.
        style: `${serverBase()}/services/styles/auto/all.json`,
        hash: true,
        transformRequest: mapRequest,
    });
    m.addControl(new maplibregl.NavigationControl(), 'top-right');
    m.addControl(new maplibregl.ScaleControl({ unit: 'metric' }), 'bottom-right');
    m.on('error', e => {
        if (e?.error?.name === 'AbortError' || e?.error?.message === 'AbortError') return;
        if (e?.error?.message) console.warn('[map]', e.error.message);
    });
    m.on('mousemove', e => {
        els.hover.style.display = 'inline-block';
        els.hover.textContent =
            `lng ${e.lngLat.lng.toFixed(4)}  lat ${e.lngLat.lat.toFixed(4)}  · z ${m.getZoom().toFixed(2)}`;
    });
    m.on('mouseout', () => { els.hover.style.display = 'none'; });
    m.on('click', (e) => { handleMapPickClick(e); });
    // Fleet markers are a GeoJSON source updated via setData() on the 3s data
    // tick — no tile re-fetch, so zoom/pan never flash the icons.

    // Build per-category vehicle icons at runtime (SDF so icon-color tints
    // them) — pointed ship hulls scaled by AIS length, distinct plane
    // silhouettes per ICAO size class. Done at load() so the symbol layer
    // can reference them via icon-image immediately.
    m.once('load', () => {
        registerFleetIcons(m).catch(err =>
            console.warn('[fleet icons] failed to register:', err));
    });
    // ESC cancels pick mode anywhere.
    document.addEventListener('keydown', (e) => {
        if (e.key === 'Escape' && pickModeActive) setPickMode(false);
    });

    state.map = m;
    await maybeMountLayersControl(m);
    m.once('load', () => {
        syncMap();
    });
}

async function maybeMountLayersControl(_m: MlMap): Promise<void> {
    // The npm-distributed `maplibre-gl-layers-control` package ships with no
    // working entry point (its package.json's `main` doesn't exist). For now we
    // rely on the hand-rolled sidebar + legend, which already cover toggles,
    // grouping, opacity (via the layers themselves), and basemap selection.
    // Re-enable this once the upstream package publishes a proper module.
}

// Idempotent reconciliation. After loadCatalog or visibility changes, ensure
// each style layer's visibility matches state.
function syncMap(): void {
    const m = state.map;
    if (!m || !m.isStyleLoaded()) return;
    for (const layer of state.layers) {
        const visible = state.visible.has(layer.id);
        for (const sid of styleIdsFor(layer)) {
            if (m.getLayer(sid)) {
                m.setLayoutProperty(sid, 'visibility', visible ? 'visible' : 'none');
            }
        }
    }
    renderLegend();
}

// ─────────────────────────── Sidebar (fallback when layers-control missing) ───────────────────────────

function setLayerVisibility(layer: Layer, visible: boolean): void {
    if (visible) state.visible.add(layer.id);
    else state.visible.delete(layer.id);
    syncMap();
    document.querySelector(`[data-layer-id="${layer.id}"]`)?.classList.toggle('active', visible);
    updateMeta();
}

function setOverlay(name: string, on: boolean): void {
    const m = state.map;
    if (!m || !m.isStyleLoaded()) return;
    const sid = `__overlay__::${name}`;
    if (on) {
        if (m.getLayer(sid)) return;
        const p = providerById(name);
        if (!p) return;
        if (!m.getSource(sid)) {
            m.addSource(sid, {
                type: 'raster', tiles: [p.tile_url], tileSize: 256, maxzoom: 19,
            });
        }
        m.addLayer({
            id: sid, type: 'raster', source: sid,
            paint: { 'raster-opacity': 0.85 },
        });
        state.overlays.add(name);
    } else {
        if (m.getLayer(sid)) m.removeLayer(sid);
        if (m.getSource(sid)) m.removeSource(sid);
        state.overlays.delete(name);
    }
    updateMeta();
}

function updateMeta(): void {
    const active = state.visible.size + state.overlays.size;
    els.meta.textContent =
        `${state.layers.length} vector · ${state.providers.length} raster · ${active} active`;
    renderLegend();
}

function renderSidebar(): void {
    // Vector layer toggles grouped by category
    els.groups.innerHTML = '';
    const byCat = new Map<string, Layer[]>();
    for (const l of state.layers) {
        const cat = l.category?.name || 'uncategorized';
        if (!byCat.has(cat)) byCat.set(cat, []);
        byCat.get(cat)!.push(l);
    }
    for (const [cat, items] of byCat) {
        const group = document.createElement('section');
        group.className = 'cat-group';
        group.innerHTML = `<h2>${escapeHtml(cat)} <span style="color:#5b6373">(${items.length})</span></h2>`;
        for (const l of items) {
            const kind = geomKindOf(l);
            const row = document.createElement('label');
            row.className = 'layer-item';
            row.dataset.layerId = l.id;
            if (state.visible.has(l.id)) row.classList.add('active');
            row.innerHTML = `
                <input type="checkbox" ${state.visible.has(l.id) ? 'checked' : ''}/>
                <span class="swatch ${kind}" style="background:${l._color}"></span>
                <span class="name">
                    <strong>${escapeHtml(l.alias || l.name)}</strong>
                    <small>${escapeHtml(l.name)} · ${escapeHtml(kind)}</small>
                </span>
            `;
            row.querySelector<HTMLInputElement>('input')!.addEventListener('change', (e) => {
                setLayerVisibility(l, (e.target as HTMLInputElement).checked);
            });
            group.appendChild(row);
        }
        els.groups.appendChild(group);
    }

    // Raster overlay toggles
    els.overlayItems.innerHTML = '';
    const overlayProviders = state.providers.filter(isOverlay);
    for (const p of overlayProviders) {
        const row = document.createElement('label');
        row.className = 'layer-item';
        if (state.overlays.has(p.name)) row.classList.add('active');
        row.innerHTML = `
            <input type="checkbox" ${state.overlays.has(p.name) ? 'checked' : ''}/>
            <span class="swatch fill" style="background:#22d3ee"></span>
            <span class="name">
                <strong>${escapeHtml(providerLabel(p))}</strong>
                <small>${escapeHtml(p.name)} · raster overlay</small>
            </span>
        `;
        row.querySelector<HTMLInputElement>('input')!.addEventListener('change', (e) => {
            setOverlay(p.name, (e.target as HTMLInputElement).checked);
            row.classList.toggle('active', (e.target as HTMLInputElement).checked);
        });
        els.overlayItems.appendChild(row);
    }
    if (overlayProviders.length === 0) {
        els.overlayItems.innerHTML =
            `<div style="padding:6px 16px;color:#5b6373;font-size:11px">No overlay providers configured.</div>`;
    }

    // Basemap dropdown — the auto-style already mounts esri_satellite at index 0;
    // changing this swaps the 'basemap' raster source URL.
    const cur = els.basemap.value;
    els.basemap.innerHTML = '<option value="__none__">None</option>';
    for (const p of state.providers) {
        if (isOverlay(p)) continue;
        const opt = document.createElement('option');
        opt.value = p.name;
        opt.textContent = providerLabel(p);
        els.basemap.appendChild(opt);
    }
    const validValues = Array.from(els.basemap.options).map(o => o.value);
    if (!validValues.includes(state.basemap)) {
        state.basemap = (state.providers.find(p => !isOverlay(p))?.name) || '__none__';
    }
    els.basemap.value = state.basemap;
    if (cur !== state.basemap) applyBasemap();

    updateMeta();
}

function applyBasemap(): void {
    const m = state.map;
    if (!m || !m.isStyleLoaded()) return;
    if (state.basemap === '__none__') {
        if (m.getLayer('basemap')) m.setLayoutProperty('basemap', 'visibility', 'none');
        return;
    }
    const p = providerById(state.basemap);
    if (!p) return;
    const src = m.getSource('basemap') as maplibregl.RasterTileSource | undefined;
    if (src && (src as any).setTiles) {
        (src as any).setTiles([p.tile_url]);
        if (m.getLayer('basemap')) m.setLayoutProperty('basemap', 'visibility', 'visible');
    }
}

// ─────────────────────────── Legend ───────────────────────────

function legendSwatch(layer: Layer): string {
    const name = layer.name;
    const base = serverBase();
    const spr = `${base}/services/map_assets/sprites/default/sprite.png`;
    if (name === 'airports') return `<img src="${spr}" style="width:14px;height:14px;object-fit:none;object-position:0 0">`;
    if (name === 'seaports') return `<img src="${spr}" style="width:14px;height:14px;object-fit:none;object-position:-32px 0">`;
    if (name === 'railway_stations') return `<img src="${spr}" style="width:14px;height:14px;object-fit:none;object-position:-96px 0">`;
    if (name === 'ferry_routes') return `<span style="display:inline-block;width:18px;height:0;border-top:2px dashed #2c7fb8;vertical-align:middle"></span>`;
    if (name === 'railways') return `<span style="display:inline-block;width:18px;height:0;border-top:3px solid #555;border-bottom:1px dashed #ddd;vertical-align:middle"></span>`;
    if (name === 'mapbox_roads') return `<span style="display:inline-block;width:18px;height:0;border-top:2.5px solid #000;vertical-align:middle"></span>`;
    const kind = geomKindOf(layer);
    const color = layer._color || '#888';
    if (kind === 'line') return `<span style="display:inline-block;width:18px;height:0;border-top:2.5px solid ${color};vertical-align:middle"></span>`;
    if (kind === 'fill') return `<span style="display:inline-block;width:14px;height:10px;background:${color};opacity:0.5;border:1px solid ${color}"></span>`;
    return `<span style="display:inline-block;width:10px;height:10px;border-radius:50%;background:${color};border:1px solid #fff"></span>`;
}

function legendRow(label: string, swatchHtml: string): string {
    return `<div style="display:flex;align-items:center;gap:6px;padding:1px 0">
        <span style="flex:0 0 22px;display:inline-flex;justify-content:center">${swatchHtml}</span>
        <span>${escapeHtml(label)}</span>
    </div>`;
}

function renderLegend(): void {
    const rows: string[] = [];
    for (const l of state.layers) {
        if (!state.visible.has(l.id)) continue;
        rows.push(legendRow(l.alias || l.name, legendSwatch(l)));
    }
    for (const name of state.overlays) {
        const p = providerById(name);
        const label = p ? providerLabel(p) : name;
        rows.push(legendRow(label, `<span style="display:inline-block;width:14px;height:10px;background:#22d3ee;opacity:0.7;border:1px solid #0891b2"></span>`));
    }
    // OSM toggles
    if (osm.tAdmin.checked) rows.push(legendRow('OSM Admin', `<span style="display:inline-block;width:14px;height:10px;background:#3b82f6;opacity:0.2;border:1px solid #1e40af"></span>`));
    if (state.osm.selected) rows.push(legendRow('Selected admin zone', `<span style="display:inline-block;width:14px;height:10px;background:#f97316;opacity:0.28;border:2px solid #f97316"></span>`));
    if (osm.tRoads.checked) rows.push(legendRow('OSM Roads (black)', `<span style="display:inline-block;width:18px;height:0;border-top:2.5px solid #000;vertical-align:middle"></span>`));
    if (osm.tBuildings.checked) rows.push(legendRow('OSM Buildings', `<span style="display:inline-block;width:14px;height:10px;background:#a78bfa;opacity:0.6;border:1px solid #7c3aed"></span>`));
    if (state.fleet.enabled && state.fleet.loaded) {
        rows.push(legendRow('Fleet aircraft (3D)', `<span style="font-size:13px;line-height:1">✈️</span>`));
        rows.push(legendRow('Fleet marine', `<span style="font-size:13px;line-height:1">🚢</span>`));
    }
    if (state.basemap && state.basemap !== '__none__') {
        const p = providerById(state.basemap);
        rows.push(`<div style="display:flex;align-items:center;gap:6px;padding:3px 0 0;margin-top:3px;border-top:1px solid #232831;color:#7d8593;font-size:10.5px">
            <span style="flex:0 0 22px">▦</span>
            <span>basemap: ${escapeHtml(p ? providerLabel(p) : state.basemap)}</span>
        </div>`);
    }
    els.legendItems.innerHTML = rows.length ? rows.join('')
        : '<div style="color:#5b6373;font-size:10.5px;padding:2px 0">No layers visible</div>';
}

// ─────────────────────────── Catalog ───────────────────────────

async function loadCatalog(): Promise<void> {
    setStatus('loading…', 'busy');
    const base = serverBase();
    try {
        const [layersRes, providersRes] = await Promise.all([
            fetch(`${base}/api/catalog/layer`, requestInit()),
            fetch(`${base}/api/raster/providers`, requestInit()),
        ]);
        if (!layersRes.ok) throw new Error(`/api/catalog/layer → HTTP ${layersRes.status}`);
        if (!providersRes.ok) throw new Error(`/api/raster/providers → HTTP ${providersRes.status}`);

        const layers: Layer[] = await layersRes.json();
        const providers: RasterProvider[] = await providersRes.json();
        layers.forEach((l, i) => { l._color = PALETTE[i % PALETTE.length]; });
        state.layers = layers;
        state.providers = providers;
        state.visible = new Set(layers.map(l => l.id));
        const preferred = providers.find(p => p.name === 'osm')
            || providers.find(p => !isOverlay(p));
        state.basemap = preferred ? preferred.name : '__none__';
        state.overlays = new Set();

        await initMap();
        if (state.map!.isStyleLoaded()) syncMap();
        else state.map!.once('load', () => syncMap());
        renderSidebar();
        setStatus(`connected · ${layers.length} vector · ${providers.length} raster`, 'ok');
    } catch (e: any) {
        setStatus(`error: ${e.message}`, 'err');
        state.layers = [];
        state.providers = [];
        state.visible.clear();
        state.overlays.clear();
        renderSidebar();
    }
}

async function fitVisible(): Promise<void> {
    state.map?.fitBounds([[28, -12], [42, 0]], { padding: 60, duration: 600 });
}

// ─────────────────────────── Tanzania OSM panel ───────────────────────────

const osm = {
    status: getEl<HTMLSpanElement>('osm-status'),
    tree: getEl<HTMLDivElement>('osm-tree'),
    selectedLabel: getEl<HTMLSpanElement>('osm-selected'),
    clearBtn: getEl<HTMLButtonElement>('osm-clear'),
    tAdmin: getEl<HTMLInputElement>('osm-toggle-admin'),
    tRoads: getEl<HTMLInputElement>('osm-toggle-roads'),
    tBuildings: getEl<HTMLInputElement>('osm-toggle-buildings'),
    pickBtn: getEl<HTMLButtonElement>('osm-pick-mode'),
};

const fleet = {
    status: getEl<HTMLSpanElement>('fleet-status'),
    toggle: getEl<HTMLInputElement>('fleet-toggle'),
    items: getEl<HTMLDivElement>('fleet-items'),
    refresh: getEl<HTMLButtonElement>('fleet-refresh'),
};

// ─────────────────────────── Admin pick-on-map mode ───────────────────────────

let pickModeActive = false;

function setPickMode(on: boolean): void {
    pickModeActive = on;
    osm.pickBtn.classList.toggle('active', on);
    els.mapEl.classList.toggle('pick-mode', on);
    els.pickBanner.style.display = on ? 'flex' : 'none';
    // The admin layer must be visible for queryRenderedFeatures to hit; force
    // it on while picking (don't touch the user's checkbox afterwards).
    if (on && !osm.tAdmin.checked) {
        osmEnsureLayer('admin', true);
    }
}

function findOsmNodeByOsmId(nodes: OsmTreeNode[], osmId: number): OsmTreeNode | null {
    for (const n of nodes) {
        if (n.osm_id === osmId) return n;
        if (n.children?.length) {
            const hit = findOsmNodeByOsmId(n.children, osmId);
            if (hit) return hit;
        }
    }
    return null;
}

function handleMapPickClick(e: maplibregl.MapMouseEvent): void {
    if (!pickModeActive) return;
    const m = state.map;
    if (!m) return;
    const feats = m.queryRenderedFeatures(e.point, { layers: [OSM_LYR.admin] });
    if (!feats.length) return;
    const f = feats[0];
    const props: any = f.properties || {};
    const osmId = Number(props.osm_id ?? props.id);
    if (!Number.isFinite(osmId)) return;
    const node = findOsmNodeByOsmId(state.osm.tree, osmId);
    if (node) {
        osmSelect(node);
        setPickMode(false);
    } else {
        // No tree entry — still fill the polygon using the raw id.
        state.osm.selected = {
            osm_id: osmId,
            name: String(props.name ?? `admin ${osmId}`),
            admin_level: Number(props.admin_level ?? 0),
            bbox: { min_lon: 0, min_lat: 0, max_lon: 0, max_lat: 0 },
            children: [],
        };
        osm.selectedLabel.innerHTML =
            `Selection: <strong>${escapeHtml(String(props.name ?? osmId))}</strong>`;
        osmEnsureSelectedZoneLayer();
        renderLegend();
        setPickMode(false);
    }
}

// Fleet 2D markers are driven by an in-memory GeoJSON source updated with
// setData() on each refresh. MapLibre diffs GeoJSON in place, so live position
// updates don't flash (unlike a vector source whose tiles must be re-fetched).
// Airborne aircraft are excluded here — they're rendered as 3D models by
// Fleet3DLayer. Ships and on-ground planes are the silhouette icons.
const FLEET_GEOJSON_SRC = '__fleet_geojson__';
const FLEET_POINTS = '__fleet_points__';   // ships/other — SDF icons, color-tinted
const FLEET_PLANES = '__fleet_planes__';   // on-ground aircraft — non-SDF GLB icon
const FLEET_LABELS = '__fleet_labels__';

// Altitude (m) at/above which a flight is "airborne" and handed to the 3D
// layer. Keep in sync with AIRBORNE_MIN_ALT_M in fleet-3d.ts.
const FLEET_AIRBORNE_MIN_ALT_M = 30;

function fleetIsAirborne(v: FleetVehicle): boolean {
    return v.category === 'flight' && (v.altitude_m ?? 0) >= FLEET_AIRBORNE_MIN_ALT_M;
}

// Build a GeoJSON FeatureCollection of all fleet markers. Airborne aircraft are
// included but flagged `_airborne` so their flat icon is hidden (the 3D model
// is what you see) — the invisible point keeps them clickable for selection,
// labels and trails. Each feature carries the vehicle's properties so the
// icon/color expressions and the click popup keep working.
function fleetToGeoJSON(vehicles: FleetVehicle[]): GeoJSON.FeatureCollection {
    const features: GeoJSON.Feature[] = [];
    for (const v of vehicles) {
        if (!Number.isFinite(v.lng) || !Number.isFinite(v.lat)) continue;
        features.push({
            type: 'Feature',
            geometry: { type: 'Point', coordinates: [v.lng, v.lat] },
            properties: { ...v, _airborne: fleetIsAirborne(v) },
        });
    }
    return { type: 'FeatureCollection', features };
}

// Per-vehicle position history (keyed by id) accumulated from successive
// live.json refreshes — live.json carries no trail, so we build it client-side.
const TRAIL_MAX_POINTS = 60;
const fleetTrailHistory = new Map<string, Array<{ lng: number; lat: number; alt: number }>>();
let selectedFleetId: string | null = null;

function fleetRecordHistory(vehicles: FleetVehicle[]): void {
    const seen = new Set<string>();
    for (const v of vehicles) {
        if (!v.id || !Number.isFinite(v.lng) || !Number.isFinite(v.lat)) continue;
        seen.add(v.id);
        let hist = fleetTrailHistory.get(v.id);
        if (!hist) { hist = []; fleetTrailHistory.set(v.id, hist); }
        const last = hist[hist.length - 1];
        const alt = v.altitude_m ?? 0;
        if (!last || last.lng !== v.lng || last.lat !== v.lat) {
            hist.push({ lng: v.lng, lat: v.lat, alt });
            if (hist.length > TRAIL_MAX_POINTS) hist.shift();
        }
    }
    // Forget history for vehicles that have left the feed (except the selected
    // one, so its trail survives a momentary dropout).
    for (const id of fleetTrailHistory.keys()) {
        if (!seen.has(id) && id !== selectedFleetId) fleetTrailHistory.delete(id);
    }
}

function fleetPushSelectedTrail(): void {
    if (!selectedFleetId) { fleet3d?.setSelectedTrail(null); return; }
    fleet3d?.setSelectedTrail(fleetTrailHistory.get(selectedFleetId) ?? null);
}

function fleetUpdateGeoJSON(): void {
    const m = state.map;
    if (!m) return;
    const src = m.getSource(FLEET_GEOJSON_SRC) as maplibregl.GeoJSONSource | undefined;
    if (!src) return;
    src.setData(fleetToGeoJSON(state.fleet.enabled ? state.fleet.vehicles : []));
}

// MarineTraffic-style AIS palette + flight/bolt accents. Used as both a paint
// fallback and the per-feature color when the MVT didn't carry one.
function fleetColorExpr(): any[] {
    return [
        'coalesce',
        ['get', 'color'],
        [
            'match', ['get', 'category'],
            'flight', [
                'case',
                ['==', ['get', 'on_ground'], true], '#9ca3af',
                '#f59e0b',
            ],
            'marine', [
                'match', ['get', 'sub_category'],
                'cargo', '#2ecc71',
                'container', '#2ecc71', 'bulk_carrier', '#2ecc71', 'general_cargo', '#2ecc71',
                'reefer', '#27ae60', 'ro_ro_cargo', '#27ae60', 'vehicle_carrier', '#27ae60',
                'tanker', '#e74c3c',
                'oil_tanker', '#e74c3c', 'chemical_tanker', '#c0392b',
                'lng_carrier', '#e67e22', 'lpg_carrier', '#e67e22', 'product_tanker', '#e74c3c',
                'passenger', '#3498db', 'cruise', '#3498db', 'ferry', '#3498db',
                'ro_ro_passenger', '#3498db', 'yacht', '#8e44ad',
                'highspeed', '#f1c40f',
                'tug', '#5dade2', 'pilot', '#16a085', 'sar', '#e74c3c',
                'fishing', '#e67e22', 'fishing_vessel', '#e67e22',
                'sailing', '#9b59b6', 'pleasure', '#8e44ad',
                'military', '#1a3c6e', 'naval', '#1a3c6e', 'patrol', '#1a3c6e',
                'dredger', '#95a5a6',
                '#7f8c8d',
            ],
            'cargo', '#2ecc71',
            'tanker', '#e74c3c',
            'passenger', '#3498db',
            'highspeed', '#f1c40f',
            'tug', '#5dade2',
            'fishing', '#e67e22',
            'pleasure', '#8e44ad',
            'sailing', '#9b59b6',
            'military', '#1a3c6e',
            'sar', '#e74c3c',
            'pilot', '#16a085',
            'law_enforcement', '#2c3e50',
            'dredger', '#95a5a6',
            'wig', '#f39c12',
            'navaid', '#E8807C',
            'other', '#7f8c8d',
            'unknown', '#bdc3c7',
            'bolt', '#34D186',
            '#94a3b8',
        ],
    ];
}

function shipIconBySubcategoryExpr(): any[] {
    return [
        'match', ['coalesce', ['get', 'sub_category'], 'other'],
        'cargo', 'mvt-ship-cargo',
        'container', 'mvt-ship-cargo', 'bulk_carrier', 'mvt-ship-cargo',
        'general_cargo', 'mvt-ship-cargo', 'reefer', 'mvt-ship-cargo',
        'ro_ro_cargo', 'mvt-ship-cargo', 'vehicle_carrier', 'mvt-ship-cargo',
        'heavy_lift', 'mvt-ship-cargo',
        'tanker', 'mvt-ship-tanker',
        'oil_tanker', 'mvt-ship-tanker', 'chemical_tanker', 'mvt-ship-tanker',
        'lng_carrier', 'mvt-ship-tanker', 'lpg_carrier', 'mvt-ship-tanker',
        'product_tanker', 'mvt-ship-tanker',
        'passenger', 'mvt-ship-passenger', 'cruise', 'mvt-ship-passenger',
        'ferry', 'mvt-ship-ferry', 'ro_ro_passenger', 'mvt-ship-ferry',
        'fishing', 'mvt-ship-fishing', 'fishing_vessel', 'mvt-ship-fishing',
        'tug', 'mvt-ship-tug', 'pusher', 'mvt-ship-tug', 'pilot', 'mvt-ship-tug',
        'sailing', 'mvt-ship-sailing', 'yacht', 'mvt-ship-sailing',
        'pleasure', 'mvt-ship-sailing',
        'mvt-ship-other',
    ];
}

// Each icon is rendered to a small canvas (white on transparent), then handed
// to addImage() with sdf:true so MapLibre can tint it via icon-color. Shapes
// point "up" at heading 0 so icon-rotate lines them up with the course.
const FLEET_ICON_DEFS: Array<{ id: string; w: number; h: number; svg: string }> = [
    // Ship hulls — pointed bow at top, color via SDF tint.
    { id: 'mvt-ship-cargo', w: 22, h: 70, svg:
        '<path d="M11 0 L18 14 L18 60 L14 70 L8 70 L4 60 L4 14 Z" fill="#fff"/>' },
    { id: 'mvt-ship-tanker', w: 22, h: 72, svg:
        '<path d="M11 0 L18 16 L18 64 L11 72 L4 64 L4 16 Z" fill="#fff"/>' },
    { id: 'mvt-ship-passenger', w: 26, h: 64, svg:
        '<path d="M13 0 L22 16 L22 56 L18 64 L8 64 L4 56 L4 16 Z" fill="#fff"/>' +
        '<rect x="9" y="22" width="8" height="22" rx="1.5" fill="#fff" fill-opacity="0.55"/>' },
    { id: 'mvt-ship-ferry', w: 24, h: 56, svg:
        '<path d="M12 0 L20 14 L20 48 L17 56 L7 56 L4 48 L4 14 Z" fill="#fff"/>' +
        '<rect x="8" y="20" width="8" height="18" rx="1" fill="#fff" fill-opacity="0.5"/>' },
    { id: 'mvt-ship-fishing', w: 18, h: 44, svg:
        '<path d="M9 0 L15 10 L15 38 L12 44 L6 44 L3 38 L3 10 Z" fill="#fff"/>' },
    { id: 'mvt-ship-tug', w: 18, h: 32, svg:
        '<path d="M9 0 L15 8 L15 26 L12 32 L6 32 L3 26 L3 8 Z" fill="#fff"/>' },
    { id: 'mvt-ship-sailing', w: 16, h: 44, svg:
        '<path d="M8 0 L14 14 L14 38 L11 44 L5 44 L2 38 L2 14 Z" fill="#fff"/>' +
        '<path d="M8 4 L13 22 L8 22 Z" fill="#fff" fill-opacity="0.6"/>' },
    { id: 'mvt-ship-other', w: 20, h: 50, svg:
        '<path d="M10 0 L16 12 L16 42 L13 50 L7 50 L4 42 L4 12 Z" fill="#fff"/>' },
    // Aircraft silhouettes — wings horizontal, nose up.
    { id: 'mvt-plane-light', w: 32, h: 32, svg:
        '<path d="M16 1 L19 11 L29 18 L29 21 L19 19 L18 26 L22 29 L22 31 L16 30 L10 31 L10 29 L14 26 L13 19 L3 21 L3 18 L13 11 Z" fill="#fff"/>' },
    { id: 'mvt-plane-medium', w: 40, h: 40, svg:
        '<path d="M20 1 L23 13 L38 22 L38 26 L23 23 L22 33 L26 37 L26 39 L20 38 L14 39 L14 37 L18 33 L17 23 L2 26 L2 22 L17 13 Z" fill="#fff"/>' },
    { id: 'mvt-plane-heavy', w: 52, h: 52, svg:
        '<path d="M26 1 L30 15 L50 26 L50 31 L30 28 L29 42 L34 48 L34 51 L26 50 L18 51 L18 48 L23 42 L22 28 L2 31 L2 26 L22 15 Z" fill="#fff"/>' },
    { id: 'mvt-helicopter', w: 36, h: 36, svg:
        '<rect x="2" y="16" width="32" height="3" rx="1.5" fill="#fff"/>' +
        '<rect x="16" y="2" width="3" height="32" rx="1.5" fill="#fff"/>' +
        '<circle cx="18" cy="18" r="6" fill="#fff"/>' },
    // Bolt — car silhouette.
    { id: 'mvt-car', w: 26, h: 38, svg:
        '<path d="M13 1 L20 8 L20 30 L18 37 L8 37 L6 30 L6 8 Z" fill="#fff"/>' +
        '<rect x="9" y="11" width="8" height="6" rx="1" fill="#fff" fill-opacity="0.5"/>' },
];

async function rasterizeSvg(svg: string, w: number, h: number, pixelRatio = 2): Promise<ImageData> {
    const blob = new Blob([svg], { type: 'image/svg+xml;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    try {
        const img = new Image();
        img.width = w;
        img.height = h;
        img.src = url;
        await new Promise<void>((resolve, reject) => {
            img.onload = () => resolve();
            img.onerror = () => reject(new Error(`SVG decode failed`));
        });
        const canvas = document.createElement('canvas');
        canvas.width = Math.max(1, Math.round(w * pixelRatio));
        canvas.height = Math.max(1, Math.round(h * pixelRatio));
        const ctx = canvas.getContext('2d');
        if (!ctx) throw new Error('No 2D context');
        ctx.clearRect(0, 0, canvas.width, canvas.height);
        ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
        return ctx.getImageData(0, 0, canvas.width, canvas.height);
    } finally {
        URL.revokeObjectURL(url);
    }
}

let fleetIconsRegistered = false;
async function registerFleetIcons(m: any): Promise<void> {
    if (fleetIconsRegistered) return;
    let ok = 0;
    try {
        // The flat plane icon (used for on-ground aircraft) is rendered from the
        // real GLB. No fallback: if it can't render we simply don't show a plane
        // icon — never a generic orange marker.
        const data = await renderAirplaneGlbIcon(72);
        if (m.hasImage?.('mvt-plane-glb')) m.removeImage('mvt-plane-glb');
        m.addImage('mvt-plane-glb', data, { pixelRatio: 2 });
        ok++;
    } catch (e) {
        console.warn('[fleet icons] GLB airplane icon failed; on-ground planes will be hidden (no fallback):', e);
    }
    for (const def of FLEET_ICON_DEFS) {
        if (m.hasImage && m.hasImage(def.id)) { ok++; continue; }
        const svg =
            `<svg xmlns="http://www.w3.org/2000/svg" width="${def.w}" height="${def.h}" viewBox="0 0 ${def.w} ${def.h}">${def.svg}</svg>`;
        try {
            const data = await rasterizeSvg(svg, def.w, def.h, 2);
            // SDF lets icon-color tint the white shape per feature; pixelRatio
            // tells MapLibre the source is hi-DPI so it down-samples cleanly.
            m.addImage(def.id, data, { sdf: true, pixelRatio: 2 });
            ok++;
        } catch (e) {
            console.warn(`[fleet icons] failed to register ${def.id}:`, e);
        }
    }
    fleetIconsRegistered = ok > 0;
    console.info(`[fleet icons] registered ${ok}/${FLEET_ICON_DEFS.length}`);
    // Nudge the symbol layers to re-paint now that the images exist (otherwise
    // they show nothing until the next style mutation).
    if (m.getLayer(FLEET_POINTS)) {
        m.setLayoutProperty(FLEET_POINTS, 'icon-image', fleetGroundIconExpr() as any);
    }
    if (m.getLayer(FLEET_PLANES)) {
        m.setLayoutProperty(FLEET_PLANES, 'icon-image', 'mvt-plane-glb');
    }
}

type GlbJson = {
    accessors: Array<{
        bufferView: number;
        byteOffset?: number;
        componentType: number;
        count: number;
        type: string;
    }>;
    bufferViews: Array<{ byteOffset?: number; byteLength: number; byteStride?: number }>;
    materials?: Array<{
        pbrMetallicRoughness?: { baseColorFactor?: [number, number, number, number] };
    }>;
    meshes: Array<{
        primitives: Array<{
            attributes: { POSITION: number };
            indices?: number;
            material?: number;
        }>;
    }>;
};

function readGlbChunks(buffer: ArrayBuffer): { json: GlbJson; bin: ArrayBuffer } {
    const view = new DataView(buffer);
    const magic = view.getUint32(0, true);
    const version = view.getUint32(4, true);
    if (magic !== 0x46546c67 || version !== 2) {
        throw new Error('Not a glTF 2.0 binary');
    }

    let offset = 12;
    let json: GlbJson | null = null;
    let bin: ArrayBuffer | null = null;
    while (offset + 8 <= buffer.byteLength) {
        const length = view.getUint32(offset, true);
        const type = view.getUint32(offset + 4, true);
        const dataOffset = offset + 8;
        const chunk = buffer.slice(dataOffset, dataOffset + length);
        if (type === 0x4e4f534a) {
            json = JSON.parse(new TextDecoder().decode(chunk).trim()) as GlbJson;
        } else if (type === 0x004e4942) {
            bin = chunk;
        }
        offset = dataOffset + length;
    }
    if (!json || !bin) throw new Error('GLB is missing JSON or BIN chunks');
    return { json, bin };
}

function accessorView(json: GlbJson, bin: ArrayBuffer, accessorIndex: number): DataView {
    const accessor = json.accessors[accessorIndex];
    const bv = json.bufferViews[accessor.bufferView];
    const offset = (bv.byteOffset || 0) + (accessor.byteOffset || 0);
    return new DataView(bin, offset, bv.byteLength - (accessor.byteOffset || 0));
}

function readPositions(json: GlbJson, bin: ArrayBuffer, accessorIndex: number): Array<[number, number, number]> {
    const accessor = json.accessors[accessorIndex];
    if (accessor.componentType !== 5126 || accessor.type !== 'VEC3') {
        throw new Error('Only FLOAT VEC3 positions are supported');
    }
    const bv = json.bufferViews[accessor.bufferView];
    const stride = bv.byteStride || 12;
    const view = accessorView(json, bin, accessorIndex);
    const positions: Array<[number, number, number]> = [];
    for (let i = 0; i < accessor.count; i++) {
        const o = i * stride;
        positions.push([
            view.getFloat32(o, true),
            view.getFloat32(o + 4, true),
            view.getFloat32(o + 8, true),
        ]);
    }
    return positions;
}

function readIndices(json: GlbJson, bin: ArrayBuffer, accessorIndex: number): number[] {
    const accessor = json.accessors[accessorIndex];
    const view = accessorView(json, bin, accessorIndex);
    const indices: number[] = [];
    for (let i = 0; i < accessor.count; i++) {
        if (accessor.componentType === 5123) indices.push(view.getUint16(i * 2, true));
        else if (accessor.componentType === 5125) indices.push(view.getUint32(i * 4, true));
        else if (accessor.componentType === 5121) indices.push(view.getUint8(i));
        else throw new Error(`Unsupported index component type ${accessor.componentType}`);
    }
    return indices;
}

function materialColor(json: GlbJson, materialIndex = 0): [number, number, number, number] {
    const factor = json.materials?.[materialIndex]?.pbrMetallicRoughness?.baseColorFactor;
    return factor || [0.96, 0.56, 0.05, 1];
}

async function renderAirplaneGlbIcon(size = 72): Promise<ImageData> {
    const res = await fetch(`${serverBase()}/services/map_assets/models/airplane.glb`, requestInit());
    if (!res.ok) throw new Error(`airplane.glb HTTP ${res.status}`);
    const { json, bin } = readGlbChunks(await res.arrayBuffer());
    const primitive = json.meshes[0]?.primitives[0];
    if (!primitive) throw new Error('No mesh primitive in airplane.glb');

    const positions = readPositions(json, bin, primitive.attributes.POSITION);
    const indices = primitive.indices !== undefined
        ? readIndices(json, bin, primitive.indices)
        : positions.map((_, i) => i);
    const [r, g, b, a] = materialColor(json, primitive.material || 0);

    const pixelRatio = 2;
    const canvas = document.createElement('canvas');
    canvas.width = size * pixelRatio;
    canvas.height = size * pixelRatio;
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('No 2D context');
    ctx.scale(pixelRatio, pixelRatio);
    ctx.clearRect(0, 0, size, size);

    const xs = positions.map(p => p[0]);
    const ys = positions.map(p => p[1]);
    const zs = positions.map(p => p[2]);
    const minX = Math.min(...xs), maxX = Math.max(...xs);
    const minY = Math.min(...ys), maxY = Math.max(...ys);
    const minZ = Math.min(...zs), maxZ = Math.max(...zs);
    const pad = 7;
    const scale = Math.min((size - pad * 2) / (maxX - minX || 1), (size - pad * 2) / (maxZ - minZ || 1));
    const cx = (minX + maxX) / 2;
    const cz = (minZ + maxZ) / 2;
    const project = ([x, _y, z]: [number, number, number]) => [
        size / 2 + (x - cx) * scale,
        size / 2 - (z - cz) * scale,
    ] as [number, number];

    const triangles: Array<{ pts: Array<[number, number, number]>; lift: number }> = [];
    for (let i = 0; i + 2 < indices.length; i += 3) {
        const pts = [positions[indices[i]], positions[indices[i + 1]], positions[indices[i + 2]]];
        triangles.push({ pts, lift: pts.reduce((sum, p) => sum + p[1], 0) / 3 });
    }
    triangles.sort((a, b) => a.lift - b.lift);

    // Shaded fill only — no per-triangle wireframe stroke (it dominated the
    // pixel budget at icon size and turned the plane into a black blob) and
    // no shadow pass (same reason).
    for (const tri of triangles) {
        const shade = 0.86 + 0.18 * ((tri.lift - minY) / (maxY - minY || 1));
        const [p0, p1, p2] = tri.pts.map(project);
        ctx.beginPath();
        ctx.moveTo(p0[0], p0[1]);
        ctx.lineTo(p1[0], p1[1]);
        ctx.lineTo(p2[0], p2[1]);
        ctx.closePath();
        ctx.fillStyle = `rgba(${Math.round(r * 255 * shade)},${Math.round(g * 255 * shade)},${Math.round(b * 255 * shade)},${a})`;
        ctx.fill();
    }

    ctx.globalCompositeOperation = 'source-atop';
    const gloss = ctx.createLinearGradient(0, 0, size, size);
    gloss.addColorStop(0, 'rgba(255,255,255,0.28)');
    gloss.addColorStop(0.5, 'rgba(255,255,255,0.04)');
    gloss.addColorStop(1, 'rgba(0,0,0,0.12)');
    ctx.fillStyle = gloss;
    ctx.fillRect(0, 0, size, size);
    ctx.globalCompositeOperation = 'source-over';

    const image = ctx.getImageData(0, 0, canvas.width, canvas.height);
    if (!image.data.some((_, i) => i % 4 === 3 && image.data[i] > 0)) {
        throw new Error('Rendered GLB icon is blank');
    }
    return image;
}

// icon-image for the non-aircraft (SDF) layer: cars for Bolt, ship silhouettes
// for everything marine. All branches resolve to SDF images so icon-color tints
// them uniformly.
function fleetGroundIconExpr(): any[] {
    return [
        'case',
        ['==', ['get', 'category'], 'bolt'], 'mvt-car',
        shipIconBySubcategoryExpr(),
    ];
}

// True 3D airborne aircraft, rendered through a Three.js custom layer. Created
// lazily once the style is up and kept on top of the fleet symbol layers.
let fleet3d: Fleet3DLayer | null = null;
function ensureFleet3DLayer(m: MlMap): void {
    if (fleet3d || m.getLayer('fleet-3d-planes')) return;
    fleet3d = new Fleet3DLayer(serverBase(), 'include');
    try {
        m.addLayer(fleet3d as any);
        if (state.fleet.vehicles.length) fleet3d.setVehicles(state.fleet.vehicles);
    } catch (e) {
        console.warn('[fleet-3d] addLayer failed:', e);
        fleet3d = null;
    }
}

function fleetEnsureLayers(): void {
    const m = state.map;
    if (!m || !m.isStyleLoaded()) return;
    const visible = state.fleet.enabled ? 'visible' : 'none';
    ensureFleet3DLayer(m);

    if (!m.getSource(FLEET_GEOJSON_SRC)) {
        m.addSource(FLEET_GEOJSON_SRC, {
            type: 'geojson',
            data: fleetToGeoJSON(state.fleet.enabled ? state.fleet.vehicles : []),
        });
    }

    if (!m.getLayer(FLEET_POINTS)) {
        // Make sure runtime icons are registered; this is a no-op if they
        // were already added in the `load` handler above.
        registerFleetIcons(m).catch(() => { /* logged in registerFleetIcons */ });

        const iconSize = [
            'interpolate', ['linear'], ['zoom'],
            0, 0.5, 5, 0.62, 9, 0.8, 13, 1.0, 16, 1.3,
        ];
        const iconBase = {
            'icon-rotate': ['coalesce', ['get', 'heading'], 0],
            'icon-rotation-alignment': 'map',
            'icon-pitch-alignment': 'map',
            'icon-allow-overlap': true,
            'icon-ignore-placement': true,
        };

        // Ships + other (non-aircraft): SDF silhouettes tinted per-feature.
        // MUST be a separate layer from the planes — a symbol layer that mixes
        // SDF and non-SDF icons renders the SDF ones untinted (white).
        m.addLayer({
            id: FLEET_POINTS,
            type: 'symbol',
            source: FLEET_GEOJSON_SRC,
            filter: ['!=', ['get', 'category'], 'flight'] as any,
            layout: {
                visibility: visible,
                'icon-image': fleetGroundIconExpr() as any,
                'icon-size': iconSize as any,
                ...iconBase,
            } as any,
            paint: {
                // Per-feature color from MarineTraffic AIS classification when
                // present, falling back to the category palette.
                'icon-color': fleetColorExpr() as any,
                'icon-halo-color': '#0b1220',
                'icon-halo-width': 0.8,
                'icon-opacity': 0.96,
            } as any,
        });

        // Aircraft are rendered only as 3D GLB models (Fleet3DLayer) — no flat
        // sprite. This is an invisible point layer kept purely as a click target
        // so planes stay selectable for popups/trails.
        m.addLayer({
            id: FLEET_PLANES,
            type: 'symbol',
            source: FLEET_GEOJSON_SRC,
            filter: ['==', ['get', 'category'], 'flight'] as any,
            layout: {
                visibility: visible,
                'icon-image': 'mvt-plane-glb',
                'icon-size': iconSize as any,
                ...iconBase,
            } as any,
            paint: {
                'icon-opacity': 0,
            } as any,
        });

        // Click → popup with the rich AIS / flight data the MVT carries.
        const showFleetPopup = (e: any) => {
            const f = e.features?.[0];
            if (!f) return;
            const p = f.properties || {};
            const lngLat = f.geometry?.type === 'Point' && Array.isArray(f.geometry.coordinates)
                ? f.geometry.coordinates.slice(0, 2)
                : [e.lngLat.lng, e.lngLat.lat];
            const rows: string[] = [];
            const pushRow = (label: string, value: any) => {
                if (value === undefined || value === null || value === '') return;
                rows.push(
                    `<tr><td style="padding:1px 6px 1px 0;color:#94a3b8">${label}</td>` +
                    `<td style="padding:1px 0">${escapeHtml(String(value))}</td></tr>`);
            };
            const name = p.name || p.callsign || p.id || 'Vehicle';
            const cat = p.category || '';
            const sub = p.sub_category || '';
            const dest = p.destination;
            const flag = p.flag;
            const len = p.length_m ? `${Math.round(Number(p.length_m))} m` : '';
            const wid = p.width_m ? `${Math.round(Number(p.width_m))} m` : '';
            const dim = len && wid ? `${len} × ${wid}` : (len || wid);
            pushRow('Type', sub ? `${cat} / ${sub}` : cat);
            pushRow('Destination', dest);
            if (dim) pushRow('Dimensions', dim);
            pushRow('Flag', flag);
            pushRow('Callsign', p.callsign);
            if (p.speed_kn !== undefined) pushRow('Speed', `${Math.round(Number(p.speed_kn))} kn`);
            if (p.altitude_m !== undefined) pushRow('Altitude', `${Math.round(Number(p.altitude_m))} m`);
            if (p.heading !== undefined) pushRow('Course', `${Math.round(Number(p.heading))}°`);
            pushRow('ETA', p.eta);
            pushRow('Vehicle type', p.vehicle_type);

            const html =
                `<div style="font:13px/1.35 system-ui,sans-serif;color:#e5e7eb;min-width:220px">
                    <div style="font-weight:600;margin-bottom:4px">${escapeHtml(String(name))}</div>
                    <table style="border-collapse:collapse;font-size:12px">${rows.join('')}</table>
                </div>`;
            new maplibregl.Popup({ closeButton: true, maxWidth: '320px' })
                .setLngLat(lngLat as [number, number])
                .setHTML(html)
                .addTo(m)
                .on('close', () => {
                    if (selectedFleetId === String(p.id)) {
                        selectedFleetId = null;
                        fleetPushSelectedTrail();
                    }
                });

            // Select this vehicle → draw its 3D trail.
            if (p.id) {
                selectedFleetId = String(p.id);
                fleetPushSelectedTrail();
            }
        };
        for (const lid of [FLEET_POINTS, FLEET_PLANES]) {
            m.on('click', lid, showFleetPopup);
            m.on('mouseenter', lid, () => { m.getCanvas().style.cursor = 'pointer'; });
            m.on('mouseleave', lid, () => { m.getCanvas().style.cursor = ''; });
        }
    }
    if (!m.getLayer(FLEET_LABELS)) {
        m.addLayer({
            id: FLEET_LABELS,
            type: 'symbol',
            source: FLEET_GEOJSON_SRC,
            minzoom: 9,
            layout: {
                visibility: visible,
                'text-field': ['concat', ['get', 'name'], '\n', ['coalesce', ['get', 'destination'], '']],
                'text-font': ['Noto Sans Regular'],
                'text-size': ['interpolate', ['linear'], ['zoom'], 6, 9, 13, 12],
                'text-anchor': 'top',
                'text-offset': [0, 1.15],
                'text-optional': true,
            },
            paint: {
                'text-color': '#111827',
                'text-halo-color': '#ffffff',
                'text-halo-width': 2,
            },
        });
    }

    for (const lid of [FLEET_POINTS, FLEET_PLANES, FLEET_LABELS]) {
        if (m.getLayer(lid)) m.setLayoutProperty(lid, 'visibility', visible);
    }

    // Push the latest positions into the GeoJSON source (smooth, no flash).
    fleetUpdateGeoJSON();
}

function categoryEmoji(cat: string): string {
    switch (cat) {
        case 'flight': return '✈️';
        case 'marine': return '🚢';
        case 'bolt': return '🚗';
        default: return '📍';
    }
}

function fleetRenderList(): void {
    if (!state.fleet.vehicles.length) {
        fleet.items.innerHTML =
            '<div style="padding:10px 12px;color:var(--text-faint);font-size:11px">No vehicles in view. Move the map or wait for the next refresh.</div>';
        return;
    }
    const m = state.map;
    fleet.items.innerHTML = state.fleet.vehicles.map((v, idx) => {
        const emoji = categoryEmoji(v.category);
        const speed = v.speed_kn ? `${Math.round(v.speed_kn)} kn` : '';
        const alt = v.altitude_m ? ` · ${Math.round(v.altitude_m)} m` : '';
        const sub = v.sub_category ? ` / ${escapeHtml(v.sub_category)}` : '';
        const dest = v.destination ? ` → ${escapeHtml(v.destination)}` : '';
        const meta = `${escapeHtml(v.category)}${sub}${dest}`;
        return `<div class="fleet-card" data-idx="${idx}">
            <div class="row1">
                <span>${emoji}</span>
                <strong>${escapeHtml(v.name)}</strong>
                ${speed ? `<span class="badge">${speed}${alt}</span>` : ''}
            </div>
            <div class="meta">${meta}</div>
        </div>`;
    }).join('');
    // Clicking a card flies the map to the vehicle.
    fleet.items.querySelectorAll<HTMLDivElement>('.fleet-card').forEach(el => {
        el.addEventListener('click', () => {
            const idx = Number(el.dataset.idx);
            const v = state.fleet.vehicles[idx];
            if (m && v) m.flyTo({ center: [v.lng, v.lat], zoom: Math.max(m.getZoom(), 11), duration: 800 });
        });
    });
}

async function fleetLoad(): Promise<void> {
    const m = state.map;
    if (!m || !m.isStyleLoaded()) return;
    try {
        const payloadRes = await fetch(`${serverBase()}/services/fleet/live.json`, requestInit());
        if (!payloadRes.ok) throw new Error(`live.json HTTP ${payloadRes.status}`);
        const payload: FleetPayload = await payloadRes.json();
        state.fleet.vehicles = payload.vehicles || [];
        state.fleet.loaded = true;
        fleet.status.textContent = `${state.fleet.vehicles.length} targets`;
        fleetRecordHistory(state.fleet.vehicles);
        fleetRenderList();
        fleetEnsureLayers();
        fleet3d?.setVehicles(state.fleet.enabled ? state.fleet.vehicles : []);
        fleetPushSelectedTrail();
        renderLegend();
    } catch (e: any) {
        state.fleet.loaded = false;
        state.fleet.vehicles = [];
        fleet.status.textContent = `unavailable (${e.message})`;
        fleet3d?.setVehicles([]);
        fleetRenderList();
        renderLegend();
    }
}

const OSM_SRC = { admin: '__osm_admin__', roads: '__osm_roads__', buildings: '__osm_buildings__' };
const OSM_LYR = { admin: '__osm_admin_fill__', roads: '__osm_roads_line__', buildings: '__osm_buildings_fill__' };
const OSM_SELECTED_SRC = '__osm_selected_admin__';
const OSM_SELECTED_FILL = '__osm_selected_admin_fill__';
const OSM_SELECTED_LINE = '__osm_selected_admin_line__';

function osmTileUrl(kind: 'admin' | 'roads' | 'buildings'): string {
    const base = serverBase();
    const aid = state.osm.selected ? `?admin_id=${state.osm.selected.osm_id}` : '';
    return `${base}/osm/${kind}/{z}/{x}/{y}.pbf${aid}`;
}

function osmEnsureLayer(kind: 'admin' | 'roads' | 'buildings', on: boolean): void {
    const m = state.map;
    if (!m || !m.isStyleLoaded()) return;
    const sid = OSM_SRC[kind];
    const lid = OSM_LYR[kind];
    if (m.getLayer(lid)) m.removeLayer(lid);
    if (m.getSource(sid)) m.removeSource(sid);
    if (!on) return;
    m.addSource(sid, { type: 'vector', tiles: [osmTileUrl(kind)], minzoom: 0, maxzoom: 16 });
    const layerSpec: maplibregl.LayerSpecification =
        kind === 'roads'
            ? {
                id: lid, type: 'line', source: sid, 'source-layer': 'roads',
                paint: {
                    'line-color': '#000000',
                    'line-width': ['interpolate', ['linear'], ['zoom'], 5, 0.4, 14, 1.6, 20, 4],
                    'line-opacity': 0.95,
                },
            }
            : kind === 'buildings'
                ? {
                    id: lid, type: 'fill', source: sid, 'source-layer': 'buildings',
                    paint: { 'fill-color': '#a78bfa', 'fill-opacity': 0.55, 'fill-outline-color': '#7c3aed' },
                }
                : {
                    id: lid, type: 'fill', source: sid, 'source-layer': 'admin',
                    paint: { 'fill-color': '#34d399', 'fill-opacity': 0.15, 'fill-outline-color': '#10b981' },
                };
    m.addLayer(layerSpec);
}

function osmRefreshActiveLayers(): void {
    osmEnsureLayer('admin', osm.tAdmin.checked);
    osmEnsureLayer('roads', osm.tRoads.checked);
    osmEnsureLayer('buildings', osm.tBuildings.checked);
    osmEnsureSelectedZoneLayer();
    renderLegend();
}

function osmRenderNode(node: OsmTreeNode, depth: number): HTMLElement {
    const wrap = document.createElement('div');
    wrap.style.paddingLeft = `${depth * 12}px`;
    const head = document.createElement('div');
    head.style.cssText =
        'display:flex;align-items:center;gap:4px;padding:2px 0;cursor:pointer;font-size:12px';
    const caret = document.createElement('span');
    caret.textContent = node.children && node.children.length ? '▸' : '·';
    caret.style.cssText = 'display:inline-block;width:12px;color:#5b6373';
    const label = document.createElement('span');
    label.innerHTML =
        `<strong>${escapeHtml(node.name)}</strong> <small style="color:#5b6373">L${node.admin_level}</small>`;
    label.style.flex = '1';
    head.appendChild(caret);
    head.appendChild(label);

    const kids = document.createElement('div');
    kids.style.display = 'none';
    let expanded = false;
    caret.addEventListener('click', (e) => {
        e.stopPropagation();
        if (!node.children || !node.children.length) return;
        expanded = !expanded;
        kids.style.display = expanded ? 'block' : 'none';
        caret.textContent = expanded ? '▾' : '▸';
    });
    label.addEventListener('click', (e) => { e.stopPropagation(); osmSelect(node); });

    wrap.appendChild(head);
    for (const c of node.children || []) kids.appendChild(osmRenderNode(c, depth + 1));
    wrap.appendChild(kids);
    return wrap;
}

function osmSelect(node: OsmTreeNode): void {
    state.osm.selected = node;
    osm.selectedLabel.innerHTML =
        `Selection: <b>${escapeHtml(node.name)}</b> <small>L${node.admin_level}</small>`;
    osmRefreshActiveLayers();
    osmRenderSelectedHighlight(node);
    if (node.bbox && isFinite(node.bbox.min_lon)) {
        state.map?.fitBounds(
            [[node.bbox.min_lon, node.bbox.min_lat], [node.bbox.max_lon, node.bbox.max_lat]],
            { padding: 60, duration: 600 }
        );
    }
    // Close sidebar on narrow screens after picking a place.
    if (window.matchMedia('(max-width: 720px)').matches) {
        els.sidebar.classList.remove('open');
    }
}

// Visual highlight of the selected admin: a thick orange outline + a label at
// the bbox centroid. We use a GeoJSON source rather than the OSM admin tile
// source so the highlight survives zoom levels regardless of whether the admin
// tile is currently rendered.
function osmRenderSelectedHighlight(node: OsmTreeNode | null): void {
    const m = state.map;
    if (!m || !m.isStyleLoaded()) return;
    const SRC = '__osm_selected__';
    const FILL = '__osm_selected_fill__';
    const LINE = '__osm_selected_line__';
    const LABEL = '__osm_selected_label__';
    // Remove existing
    for (const lid of [FILL, LINE, LABEL]) if (m.getLayer(lid)) m.removeLayer(lid);
    if (m.getSource(SRC)) m.removeSource(SRC);
    if (!node || !node.bbox) return;

    const bb = node.bbox;
    // Rectangle outline of the bbox — used as a coarse "you are here" marker.
    // For the precise admin polygon, MapLibre paints it via the osm_admin tile
    // layer; this highlight uses the bbox so it's instantaneous (no tile fetch).
    const cx = (bb.min_lon + bb.max_lon) / 2;
    const cy = (bb.min_lat + bb.max_lat) / 2;
    const geojson: GeoJSON.FeatureCollection = {
        type: 'FeatureCollection',
        features: [
            {
                type: 'Feature',
                properties: { name: node.name, level: node.admin_level },
                geometry: {
                    type: 'Polygon',
                    coordinates: [[
                        [bb.min_lon, bb.min_lat],
                        [bb.max_lon, bb.min_lat],
                        [bb.max_lon, bb.max_lat],
                        [bb.min_lon, bb.max_lat],
                        [bb.min_lon, bb.min_lat],
                    ]],
                },
            },
            {
                type: 'Feature',
                properties: { name: node.name, level: node.admin_level },
                geometry: { type: 'Point', coordinates: [cx, cy] },
            },
        ],
    };
    m.addSource(SRC, { type: 'geojson', data: geojson });
    m.addLayer({
        id: FILL, type: 'fill', source: SRC,
        filter: ['==', ['geometry-type'], 'Polygon'],
        paint: { 'fill-color': '#f97316', 'fill-opacity': 0.08 },
    });
    m.addLayer({
        id: LINE, type: 'line', source: SRC,
        filter: ['==', ['geometry-type'], 'Polygon'],
        paint: {
            'line-color': '#f97316',
            'line-width': ['interpolate', ['linear'], ['zoom'], 4, 1.5, 14, 3],
            'line-dasharray': [3, 2],
        },
    });
    m.addLayer({
        id: LABEL, type: 'symbol', source: SRC,
        filter: ['==', ['geometry-type'], 'Point'],
        layout: {
            'text-field': ['get', 'name'],
            'text-font': ['Noto Sans Regular'],
            'text-size': ['interpolate', ['linear'], ['zoom'], 4, 14, 12, 22],
            'text-anchor': 'center',
            'text-allow-overlap': true,
            'symbol-z-order': 'source',
        },
        paint: {
            'text-color': '#f97316',
            'text-halo-color': '#ffffff',
            'text-halo-width': 2.5,
        },
    });
    osmEnsureSelectedZoneLayer();
}

function osmEnsureSelectedZoneLayer(): void {
    const m = state.map;
    if (!m || !m.isStyleLoaded()) return;
    for (const lid of [OSM_SELECTED_FILL, OSM_SELECTED_LINE]) {
        if (m.getLayer(lid)) m.removeLayer(lid);
    }
    if (m.getSource(OSM_SELECTED_SRC)) m.removeSource(OSM_SELECTED_SRC);
    const selected = state.osm.selected;
    if (!selected) return;

    m.addSource(OSM_SELECTED_SRC, {
        type: 'vector',
        tiles: [`${serverBase()}/osm/admin/{z}/{x}/{y}.pbf?admin_id=${selected.osm_id}`],
        minzoom: 0,
        maxzoom: 16,
    });
    m.addLayer({
        id: OSM_SELECTED_FILL,
        type: 'fill',
        source: OSM_SELECTED_SRC,
        'source-layer': 'admin',
        paint: {
            'fill-color': '#f97316',
            'fill-opacity': 0.25,
        },
    });
    m.addLayer({
        id: OSM_SELECTED_LINE,
        type: 'line',
        source: OSM_SELECTED_SRC,
        'source-layer': 'admin',
        paint: {
            'line-color': '#f97316',
            'line-width': ['interpolate', ['linear'], ['zoom'], 4, 2, 12, 4],
        },
    });
}

function osmClearSelection(): void {
    state.osm.selected = null;
    osm.selectedLabel.innerHTML = `Selection: <i>none (all Tanzania)</i>`;
    osmRefreshActiveLayers();
    osmRenderSelectedHighlight(null);
}

async function osmLoadTree(): Promise<void> {
    const base = serverBase();
    osm.status.textContent = 'loading…';
    try {
        const res = await fetch(`${base}/osm/tree.json`, requestInit());
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        const bundle: OsmBundle = await res.json();
        state.osm.tree = bundle.tree || [];
        const counts = bundle.counts || ({} as OsmBundle['counts']);
        osm.status.textContent =
            `${counts.admin || 0} admin · ${counts.roads || 0} roads · ${counts.buildings || 0} buildings`;
        osm.tree.innerHTML = '';
        const roots = [...state.osm.tree].sort((a, b) => a.name.localeCompare(b.name));
        for (const r of roots) osm.tree.appendChild(osmRenderNode(r, 0));
        osmRefreshActiveLayers();
    } catch (e: any) {
        osm.status.textContent = `unavailable (${e.message})`;
        osm.tree.innerHTML = '<div style="padding:6px 8px;color:#5b6373;font-size:11px">No OSM extract on server. Configure <code>paths.osm_extract</code> and run <code>tz-extract</code>.</div>';
    }
}

osm.clearBtn.addEventListener('click', () => { osmClearSelection(); renderLegend(); });
osm.tAdmin.addEventListener('change', () => { osmRefreshActiveLayers(); });
osm.tRoads.addEventListener('change', () => { osmRefreshActiveLayers(); });
osm.tBuildings.addEventListener('change', () => { osmRefreshActiveLayers(); });
osm.pickBtn.addEventListener('click', () => { setPickMode(!pickModeActive); });
els.pickCancel.addEventListener('click', () => { setPickMode(false); });

fleet.toggle.addEventListener('change', () => {
    state.fleet.enabled = fleet.toggle.checked;
    fleetEnsureLayers();
    fleet3d?.setVehicles(state.fleet.enabled ? state.fleet.vehicles : []);
    renderLegend();
});
fleet.refresh.addEventListener('click', () => { fleetLoad(); });

// Right-panel toggle (narrow screens only — the button is hidden by CSS at
// wide viewports).
els.rightToggle.addEventListener('click', () => {
    els.rightPanel.classList.toggle('open');
});

// "Hide clouds" — dims washed-out raster pixels so vector data reads cleanly
// over satellite imagery. Default ON, persisted in localStorage.
{
    const KEY = 'mvt-viewer-hide-clouds';
    const saved = localStorage.getItem(KEY);
    const initiallyOn = saved === null ? true : saved === '1';
    const apply = (on: boolean) => {
        els.mapEl.classList.toggle('hide-clouds', on);
        els.cloudsToggle.classList.toggle('active', on);
        els.cloudsToggle.title = on
            ? 'Clouds filter ON (click to disable)'
            : 'Clouds filter OFF (click to enable)';
        localStorage.setItem(KEY, on ? '1' : '0');
    };
    apply(initiallyOn);
    els.cloudsToggle.addEventListener('click', () => {
        apply(!els.mapEl.classList.contains('hide-clouds'));
    });
}

// ─────────────────────────── Wire-up ───────────────────────────

els.reload.addEventListener('click', loadCatalog);
els.allOn.addEventListener('click', () => {
    for (const l of state.layers) setLayerVisibility(l, true);
    renderSidebar();
});
els.allOff.addEventListener('click', () => {
    for (const l of state.layers) setLayerVisibility(l, false);
    renderSidebar();
});
els.fit.addEventListener('click', fitVisible);
els.basemap.addEventListener('change', () => {
    state.basemap = els.basemap.value;
    applyBasemap();
    renderLegend();
});
els.serverUrl.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') loadCatalog();
});

// Legend collapse/expand
{
    let collapsed = false;
    els.legendToggle.addEventListener('click', () => {
        collapsed = !collapsed;
        els.legendItems.style.display = collapsed ? 'none' : '';
        els.legendToggle.textContent = collapsed ? '+' : '–';
        els.legendToggle.title = collapsed ? 'Expand' : 'Collapse';
    });
}

// Startup
loadCatalog().then(() => {
    const start = () => {
        if (!state.map) { setTimeout(start, 200); return; }
        if (!state.map.isStyleLoaded()) {
            state.map.once('load', () => {
                osmLoadTree();
                fleetLoad();
                setInterval(fleetLoad, 3000);
            });
            return;
        }
        osmLoadTree();
        fleetLoad();
        setInterval(fleetLoad, 3000);
    };
    start();
});
setInterval(refreshRoomsIfVisible, 3000);
