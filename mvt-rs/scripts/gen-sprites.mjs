// Sprite atlas generator for the MVT-RS map.
//
// Produces map_assets/sprites/default/sprite.png + sprite.json (and @2x).
// Keeps the 5 existing icons (airport, seaport, ship, railway, ferry) and
// adds 15 amenity / POI icons. Each new icon is rendered as a white symbol
// on a filled, color-coded circle background, 32x32 (and 64x64 for @2x).
//
// Usage: node scripts/gen-sprites.mjs

import sharp from 'sharp';
import { readFile, writeFile } from 'fs/promises';
import { join, dirname } from 'path';
import { fileURLToPath } from 'url';

const __dirname = dirname(fileURLToPath(import.meta.url));
const PROJECT = join(__dirname, '..');
const SPRITE_DIR = join(PROJECT, 'map_assets', 'sprites', 'default');

const ICON_SIZE = 32;
const ICONS_PER_ROW = 8;

// Special-cased full SVG icons that aren't the "white-glyph-on-circle" template.
// Each entry: { id, fullSvg(scale) -> string } — gets rasterized as-is.
const FULL_SVG_ICONS = [
    {
        id: 'tanzania_flag',
        fullSvg: (scale) => {
            const s = ICON_SIZE * scale;
            return `<svg xmlns="http://www.w3.org/2000/svg" width="${s}" height="${s}" viewBox="0 0 32 32">
                <rect width="32" height="32" fill="#1eb53a"/>
                <polygon points="32,12 32,32 12,32" fill="#00a3dd"/>
                <polygon points="32,10 32,12 12,32 10,32" fill="#fcd116"/>
                <polygon points="32,6 32,10 10,32 6,32" fill="#000000"/>
                <polygon points="32,4 32,6 6,32 4,32" fill="#fcd116"/>
            </svg>`;
        }
    }
];

// Each new icon: id, hex background color, SVG <path>/text for the foreground.
const NEW_ICONS = [
    { id: 'hospital',       bg: '#dc2626', fg: 'cross' },
    { id: 'school',         bg: '#2563eb', fg: 'letter', label: 'S' },
    { id: 'place_of_worship', bg: '#f59e0b', fg: 'dome' },
    { id: 'hotel',          bg: '#0891b2', fg: 'bed' },
    { id: 'restaurant',     bg: '#0891b2', fg: 'fork' },
    { id: 'fuel',           bg: '#16a34a', fg: 'letter', label: 'F' },
    { id: 'atm',            bg: '#16a34a', fg: 'letter', label: '$' },
    { id: 'park',           bg: '#15803d', fg: 'tree' },
    { id: 'viewpoint',      bg: '#0891b2', fg: 'eye' },
    { id: 'mountain',       bg: '#15803d', fg: 'mountain' },
    { id: 'beach',          bg: '#0891b2', fg: 'wave' },
    { id: 'police',         bg: '#1e3a8a', fg: 'shield' },
    { id: 'fire_station',   bg: '#dc2626', fg: 'flame' },
    { id: 'government',     bg: '#1e3a8a', fg: 'column' },
    { id: 'hospital_outline', bg: '#ffffff', fg: 'cross_red' }, // alt monochrome variant
];

// Returns the inner <path>/<text>/<polygon> for the foreground glyph.
function glyphSvg(kind, label) {
    switch (kind) {
        case 'cross': return `<path d="M14 8 H18 V14 H24 V18 H18 V24 H14 V18 H8 V14 H14 Z" fill="white"/>`;
        case 'cross_red': return `<path d="M14 8 H18 V14 H24 V18 H18 V24 H14 V18 H8 V14 H14 Z" fill="#dc2626"/>`;
        case 'letter': return `<text x="16" y="22" text-anchor="middle" font-family="Arial,sans-serif" font-size="16" font-weight="bold" fill="white">${label}</text>`;
        case 'dome': return `<path d="M16 8 C10 8 7 14 7 18 H25 C25 14 22 8 16 8 Z M6 19 H26 V23 H6 Z" fill="white"/>`;
        case 'bed': return `<path d="M7 14 H14 V18 H25 V22 H25 V24 H23 V22 H9 V24 H7 Z" fill="white"/><circle cx="11" cy="17" r="2" fill="white"/>`;
        case 'fork': return `<path d="M11 8 V14 H10 V8 H8 V15 C8 16 9 17 10 17 V24 H12 V17 C13 17 14 16 14 15 V8 Z M22 8 C20 8 18 10 18 14 V17 H21 V24 H23 V8 Z" fill="white"/>`;
        case 'tree': return `<path d="M16 6 L10 16 H14 L8 24 H24 L18 16 H22 Z" fill="white"/>`;
        case 'eye': return `<ellipse cx="16" cy="16" rx="9" ry="5" fill="white"/><circle cx="16" cy="16" r="3" fill="#0891b2"/>`;
        case 'mountain': return `<path d="M5 25 L12 12 L17 19 L21 15 L27 25 Z" fill="white"/>`;
        case 'wave': return `<path d="M5 18 Q9 14 13 18 T21 18 T28 18 V22 H5 Z M5 12 Q9 8 13 12 T21 12 T28 12" fill="white" stroke="white" stroke-width="1.5"/>`;
        case 'shield': return `<path d="M16 6 L24 9 V17 C24 22 16 26 16 26 C16 26 8 22 8 17 V9 Z" fill="white"/>`;
        case 'flame': return `<path d="M16 6 C13 10 13 13 15 14 C13 14 11 17 11 20 C11 24 14 26 16 26 C18 26 21 24 21 20 C21 17 19 14 17 14 C19 13 19 10 16 6 Z" fill="white"/>`;
        case 'column': return `<path d="M7 24 H25 V26 H7 Z M8 9 H24 V11 H8 Z M10 11 V24 H12 V11 Z M15 11 V24 H17 V11 Z M20 11 V24 H22 V11 Z" fill="white"/>`;
        default: return `<text x="16" y="22" text-anchor="middle" font-family="Arial" font-size="14" fill="white">?</text>`;
    }
}

function iconSvg(icon, scale = 1) {
    const s = ICON_SIZE * scale;
    const c = s / 2;
    const r = (s / 2) - (scale * 1.5);
    // For the white-bg cross_red variant, draw a colored ring instead of solid fill.
    const isOutline = icon.fg === 'cross_red';
    const bgFill = isOutline ? 'white' : icon.bg;
    const stroke = isOutline ? `stroke="#dc2626" stroke-width="${1.5 * scale}"` : '';
    // Scale the inner path by `scale` — we re-parameterize for non-1x.
    const inner = scale === 1
        ? glyphSvg(icon.fg, icon.label)
        : `<g transform="scale(${scale})">${glyphSvg(icon.fg, icon.label)}</g>`;
    return `<svg xmlns="http://www.w3.org/2000/svg" width="${s}" height="${s}" viewBox="0 0 ${s} ${s}">
        <circle cx="${c}" cy="${c}" r="${r}" fill="${bgFill}" ${stroke}/>
        ${inner}
    </svg>`;
}

async function rasterize(svg, size) {
    return sharp(Buffer.from(svg))
        .resize(size, size, { fit: 'contain', background: { r: 0, g: 0, b: 0, alpha: 0 } })
        .png()
        .toBuffer();
}

async function build(ratio) {
    const scale = ratio; // 1 or 2
    const size = ICON_SIZE * scale;

    // Load existing sprite to keep the original 5 icons.
    const oldSprite = await sharp(join(SPRITE_DIR, ratio === 2 ? 'sprite@2x.png' : 'sprite.png'))
        .ensureAlpha()
        .raw()
        .toBuffer({ resolveWithObject: true });
    const oldJson = JSON.parse(await readFile(join(SPRITE_DIR, ratio === 2 ? 'sprite@2x.json' : 'sprite.json'), 'utf8'));

    const oldNames = Object.keys(oldJson);
    const totalIcons = oldNames.length + NEW_ICONS.length + FULL_SVG_ICONS.length;
    const rows = Math.ceil(totalIcons / ICONS_PER_ROW);
    const atlasW = ICONS_PER_ROW * size;
    const atlasH = rows * size;

    // Composite: start with a transparent atlas.
    const composites = [];
    const newJson = { ...oldJson };

    // Re-place existing icons one-per-cell (they were originally in row 0).
    for (let i = 0; i < oldNames.length; i++) {
        const name = oldNames[i];
        const meta = oldJson[name];
        const oldX = meta.x;
        const oldY = meta.y;
        const w = meta.width;
        const h = meta.height;
        // Extract sub-buffer from old sprite using sharp.
        const ext = await sharp(join(SPRITE_DIR, ratio === 2 ? 'sprite@2x.png' : 'sprite.png'))
            .extract({ left: oldX, top: oldY, width: w, height: h })
            .png()
            .toBuffer();
        const col = i % ICONS_PER_ROW;
        const row = Math.floor(i / ICONS_PER_ROW);
        composites.push({ input: ext, left: col * size, top: row * size });
        newJson[name] = { x: col * size, y: row * size, width: w, height: h, pixelRatio: ratio };
    }

    // Add new icons starting after the existing block.
    for (let i = 0; i < NEW_ICONS.length; i++) {
        const idx = oldNames.length + i;
        const col = idx % ICONS_PER_ROW;
        const row = Math.floor(idx / ICONS_PER_ROW);
        const icon = NEW_ICONS[i];
        const svg = iconSvg(icon, scale);
        const buf = await rasterize(svg, size);
        composites.push({ input: buf, left: col * size, top: row * size });
        newJson[icon.id] = { x: col * size, y: row * size, width: size, height: size, pixelRatio: ratio };
    }
    // Add full-SVG icons (flags, etc.) AFTER the colored-circle batch.
    for (let i = 0; i < FULL_SVG_ICONS.length; i++) {
        const idx = oldNames.length + NEW_ICONS.length + i;
        const col = idx % ICONS_PER_ROW;
        const row = Math.floor(idx / ICONS_PER_ROW);
        const icon = FULL_SVG_ICONS[i];
        const svg = icon.fullSvg(scale);
        const buf = await rasterize(svg, size);
        composites.push({ input: buf, left: col * size, top: row * size });
        newJson[icon.id] = { x: col * size, y: row * size, width: size, height: size, pixelRatio: ratio };
    }

    const atlas = await sharp({
        create: {
            width: atlasW,
            height: atlasH,
            channels: 4,
            background: { r: 0, g: 0, b: 0, alpha: 0 }
        }
    }).composite(composites).png().toBuffer();

    const pngPath = join(SPRITE_DIR, ratio === 2 ? 'sprite@2x.png' : 'sprite.png');
    const jsonPath = join(SPRITE_DIR, ratio === 2 ? 'sprite@2x.json' : 'sprite.json');
    await writeFile(pngPath, atlas);
    await writeFile(jsonPath, JSON.stringify(newJson, null, 2));
    console.log(`Wrote ${pngPath} (${atlasW}x${atlasH}) and ${jsonPath} with ${Object.keys(newJson).length} icons`);
    void oldSprite;
}

await build(1);
await build(2);
console.log('Sprite atlas updated.');
