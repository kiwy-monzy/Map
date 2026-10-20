// fleet-3d.ts — a MapLibre custom layer that renders airborne aircraft as real
// 3D GLB models floating at their reported altitude, with:
//   • a vertical "drop line" stem from the model down to its ground track, so
//     you can read its height and where it actually is on the map when tilted;
//   • a 3D trail (following past altitude) for the currently selected aircraft.
//
// MapLibre hands custom layers the same projection matrix it uses for the rest
// of the scene, so we render a Three.js scene through that matrix: meshes and
// lines share the camera, depth buffer and pitch/bearing with the map. Aircraft
// are placed using Mercator coordinates with altitude as the Z component.

import {
    Camera,
    Scene,
    WebGLRenderer,
    DirectionalLight,
    AmbientLight,
    Matrix4,
    Vector3,
    Box3,
    Group,
    BufferGeometry,
    Float32BufferAttribute,
    LineBasicMaterial,
    Line,
    type Object3D,
} from 'three';
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';
import maplibregl from 'maplibre-gl';
import type { FleetVehicle } from './types';

// ─────────────────────────── Tunables ───────────────────────────

// Altitude is exaggerated so a cruise altitude is actually visible over a map
// that spans hundreds of km. The drop-line stem makes the real height readable.
const ALT_EXAGGERATION = 10;

// On-screen model size: the plane is kept at a roughly constant *pixel* size at
// every zoom (like a flight tracker), instead of a fixed geographic size that
// would be screen-filling when zoomed out and invisible when zoomed in. This is
// the plane's longest dimension in screen pixels.
const TARGET_PX = 54;

// Web-Mercator ground resolution (meters per pixel) at the given zoom/latitude,
// for MapLibre's 512px tiles.
function metersPerPixel(zoom: number, latDeg: number): number {
    return 78271.516 * Math.cos((latDeg * Math.PI) / 180) / Math.pow(2, zoom);
}

// If the nose points the wrong way, nudge this (degrees).
const MODEL_HEADING_OFFSET_DEG = 180;

// Minimum altitude (m) to treat a flight as airborne (and render in 3D).
const AIRBORNE_MIN_ALT_M = 30;

// Hard cap on simultaneously rendered models, nearest-to-center first.
const MAX_MODELS = 400;

/** A single point along a flight path: position + altitude in meters. */
export type TrailPoint = { lng: number; lat: number; alt: number };

export class Fleet3DLayer implements maplibregl.CustomLayerInterface {
    readonly id = 'fleet-3d-planes';
    readonly type = 'custom' as const;
    readonly renderingMode = '3d' as const;

    private map: maplibregl.Map | null = null;
    private renderer: WebGLRenderer | null = null;
    private readonly camera = new Camera();
    private readonly scene = new Scene();
    private readonly modelGroup = new Group();

    // Vertical drop-lines (model → ground track) for every airborne plane.
    // 3D path of the selected aircraft.
    private readonly trailGeom = new BufferGeometry();
    private trailLine: Line;

    private baseModel: Object3D | null = null;
    private modelReady = false;
    // 1 / (longest raw model dimension): normalizes the GLB to 1 unit. Folded
    // into the per-plane scale because the clone's matrix is overwritten.
    private modelScale = 1;

    private pool: Object3D[] = [];
    private vehicles: FleetVehicle[] = [];
    private serverBase: string;
    private credentials: RequestCredentials;

    constructor(serverBase: string, credentials: RequestCredentials = 'include') {
        this.serverBase = serverBase.replace(/\/$/, '');
        this.credentials = credentials;

        this.scene.add(this.modelGroup);
        this.scene.add(new AmbientLight(0xffffff, 1.1));
        const sun = new DirectionalLight(0xffffff, 1.4);
        sun.position.set(0.5, -1, 1).normalize();
        this.scene.add(sun);

        // The trail lives in absolute Mercator coordinates (identity matrix);
        // the camera projection maps it to clip space like everything else.
        this.trailLine = new Line(
            this.trailGeom,
            new LineBasicMaterial({ color: 0xf59e0b, transparent: true, opacity: 0.9 }),
        );
        this.trailLine.matrixAutoUpdate = false;
        this.trailLine.frustumCulled = false;
        this.trailLine.visible = false;
        this.scene.add(this.trailLine);
    }

    /** Replace the set of vehicles. Only airborne flights are rendered as 3D. */
    setVehicles(vehicles: FleetVehicle[]): void {
        this.vehicles = vehicles.filter(
            v => v.category === 'flight'
                && Number.isFinite(v.lng) && Number.isFinite(v.lat)
                && (v.altitude_m ?? 0) >= AIRBORNE_MIN_ALT_M,
        );
        this.map?.triggerRepaint();
    }

    /** Set (or clear) the 3D trail for the selected aircraft. */
    setSelectedTrail(points: TrailPoint[] | null): void {
        if (!points || points.length < 2) {
            this.trailLine.visible = false;
            this.map?.triggerRepaint();
            return;
        }
        const pos: number[] = [];
        for (const p of points) {
            const merc = maplibregl.MercatorCoordinate.fromLngLat(
                { lng: p.lng, lat: p.lat }, p.alt * ALT_EXAGGERATION,
            );
            pos.push(merc.x, merc.y, merc.z);
        }
        this.trailGeom.setAttribute('position', new Float32BufferAttribute(pos, 3));
        this.trailGeom.computeBoundingSphere();
        this.trailLine.visible = true;
        this.map?.triggerRepaint();
    }

    onAdd(map: maplibregl.Map, gl: WebGLRenderingContext): void {
        this.map = map;
        this.renderer = new WebGLRenderer({
            canvas: map.getCanvas(),
            context: gl as WebGLRenderingContext,
            antialias: true,
        });
        this.renderer.autoClear = false;
        this.loadModel().catch(err =>
            console.warn('[fleet-3d] failed to load airplane.glb:', err));
    }

    onRemove(): void {
        this.renderer?.dispose();
        this.renderer = null;
        this.pool = [];
        this.modelGroup.clear();
    }

    private async loadModel(): Promise<void> {
        const res = await fetch(
            `${this.serverBase}/services/map_assets/models/airplane.glb`,
            { credentials: this.credentials, cache: 'force-cache' },
        );
        if (!res.ok) throw new Error(`airplane.glb HTTP ${res.status}`);
        const buf = await res.arrayBuffer();
        const loader = new GLTFLoader();
        const gltf = await loader.parseAsync(buf, '');
        const model = gltf.scene;

        // Normalize: center at origin, convert Y-up→Z-up (Mercator is Z-up), and
        // scale so the longest horizontal extent is 1 unit. Per-plane matrices
        // then just translate to Mercator + scale to meters.
        model.rotation.x = Math.PI / 2;
        model.updateMatrixWorld(true);

        const box = new Box3().setFromObject(model);
        const size = new Vector3();
        const center = new Vector3();
        box.getSize(size);
        box.getCenter(center);
        const longest = Math.max(size.x, size.y) || 1;

        // IMPORTANT: the per-plane render overwrites each clone's local matrix,
        // so a scale baked into the wrapper here would be thrown away. Instead we
        // only center the model (raw units) and remember `1/longest` as
        // `modelScale`, folding it into the per-plane scale at render time.
        const wrapper = new Group();
        wrapper.add(model);
        model.position.sub(center);
        wrapper.updateMatrixWorld(true);

        this.modelScale = 1 / longest;
        this.baseModel = wrapper;
        this.modelReady = true;
        this.map?.triggerRepaint();
        console.info('[fleet-3d] airplane.glb loaded and normalized');
    }

    private ensurePool(n: number): void {
        if (!this.baseModel) return;
        while (this.pool.length < n) {
            const clone = this.baseModel.clone(true);
            clone.matrixAutoUpdate = false;
            this.pool.push(clone);
            this.modelGroup.add(clone);
        }
    }

    render(_gl: WebGLRenderingContext, matrix: ArrayLike<number> | { defaultProjectionData?: { mainMatrix: ArrayLike<number> } }): void {
        if (!this.renderer || !this.modelReady || !this.map) return;

        const raw = (matrix as any)?.defaultProjectionData?.mainMatrix ?? matrix;
        const matrixArray: number[] = Array.from(raw as ArrayLike<number>);
        if (matrixArray.length < 16) return;

        // Constant on-screen size: convert TARGET_PX to meters at the current
        // zoom/latitude so the plane looks the same size whatever the zoom.
        const zoom = this.map.getZoom();
        const center = this.map.getCenter();
        const sizeMeters = TARGET_PX * metersPerPixel(zoom, center.lat);

        // Nearest-to-center first, capped, so dense regions stay smooth.
        const visible = this.vehicles
            .map(v => ({ v, d2: (v.lng - center.lng) ** 2 + (v.lat - center.lat) ** 2 }))
            .sort((a, b) => a.d2 - b.d2)
            .slice(0, MAX_MODELS)
            .map(x => x.v);

        this.ensurePool(visible.length);
        for (const obj of this.pool) obj.visible = false;

        const rot = new Matrix4();

        for (let i = 0; i < visible.length; i++) {
            const v = visible[i];
            const obj = this.pool[i];
            obj.visible = true;

            const altM = (v.altitude_m ?? 0) * ALT_EXAGGERATION;
            const merc = maplibregl.MercatorCoordinate.fromLngLat({ lng: v.lng, lat: v.lat }, altM);
            const unitScale = merc.meterInMercatorCoordinateUnits() * sizeMeters * this.modelScale;

            const headingRad = (-(v.heading ?? 0) + MODEL_HEADING_OFFSET_DEG) * Math.PI / 180;
            rot.makeRotationZ(headingRad);

            obj.matrix.copy(
                new Matrix4()
                    .makeTranslation(merc.x, merc.y, merc.z)
                    .multiply(new Matrix4().makeScale(unitScale, unitScale, unitScale))
                    .multiply(rot),
            );
            obj.matrixWorldNeedsUpdate = true;
        }

        this.camera.projectionMatrix = new Matrix4().fromArray(matrixArray);
        this.renderer.resetState();
        this.renderer.render(this.scene, this.camera);
        this.map.triggerRepaint();
    }
}
