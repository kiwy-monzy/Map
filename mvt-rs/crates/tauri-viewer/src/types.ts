// Shared types for the MVT-RS viewer.

export type GeomKind = 'circle' | 'line' | 'fill';

export interface Category {
    name: string;
    alias?: string;
}

export interface Layer {
    id: string;
    name: string;
    alias?: string;
    geometry?: string;
    category: Category;
    zmin?: number;
    zmax?: number;
    /** Assigned by the viewer for color-coding lines/fills. */
    _color?: string;
}

export interface RasterProvider {
    name: string;
    /// Human-readable label (defaults to name).
    label?: string;
    tile_url: string;
    /// Original upstream template (for debug).
    upstream?: string;
    /// True if this provider is a transparent overlay rather than a basemap.
    is_overlay?: boolean;
    /// "config" for config.yaml providers, "db" for admin-managed ones.
    source?: 'config' | 'db';
    attribution?: string | null;
    min_zoom?: number;
    max_zoom?: number;
}

export interface Bbox {
    min_lon: number;
    min_lat: number;
    max_lon: number;
    max_lat: number;
}

export interface OsmTreeNode {
    osm_id: number;
    admin_level: number;
    name: string;
    bbox: Bbox;
    children: OsmTreeNode[];
}

export interface OsmBundleCounts {
    admin: number;
    roads: number;
    buildings: number;
    roads_by_type?: Record<string, number>;
    buildings_by_type?: Record<string, number>;
    admin_by_level?: Record<string, number>;
}

export interface OsmBundle {
    tree: OsmTreeNode[];
    road_types: string[];
    building_types: string[];
    counts: OsmBundleCounts;
}

export interface FleetVehicle {
    id: string;
    name: string;
    category: string;
    sub_category: string;
    lat: number;
    lng: number;
    heading: number;
    speed_kn: number;
    altitude_m?: number | null;
    from?: string | null;
    destination?: string | null;
    icon: string;
    color: string;
}

export interface FleetPayload {
    provider: string;
    sources: string[];
    vehicles: FleetVehicle[];
}
