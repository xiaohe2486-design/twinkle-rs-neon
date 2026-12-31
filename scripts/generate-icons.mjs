// Zero-dependency generator for crisp PNG and ICO app/tray icons.
// Run via: node scripts/generate-icons.mjs
import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const iconsDir = path.resolve(__dirname, "../src-tauri/icons");
fs.mkdirSync(iconsDir, { recursive: true });

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) {
      c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
    }
  }
  return (c ^ 0xffffffff) >>> 0;
}

function makeChunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, "ascii");
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([len, typeBuf, data, crcBuf]);
}

function encodePng(width, height, rgba) {
  const signature = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (stride + 1)] = 0; // filter None
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  const compressed = zlib.deflateSync(raw, { level: 9 });
  return Buffer.concat([
    signature,
    makeChunk("IHDR", ihdr),
    makeChunk("IDAT", compressed),
    makeChunk("IEND", Buffer.alloc(0)),
  ]);
}

// Render a minimalist Windows 11 Fluent brightness sun icon (RGBA)
function renderSunIcon(size) {
  const buf = Buffer.alloc(size * size * 4);
  const cx = (size - 1) / 2;
  const cy = (size - 1) / 2;
  const rCore = size * 0.21;
  const rInner = size * 0.31;
  const rOuter = size * 0.44;
  const rayHalfWidth = Math.max(1.0, size * 0.042);

  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const dx = x - cx;
      const dy = y - cy;
      const dist = Math.hypot(dx, dy);

      // Soft anti-aliased alpha for center disc
      let alpha = Math.max(0, Math.min(1, rCore + 0.7 - dist));

      // 8 symmetric sun rays
      for (let i = 0; i < 8; i++) {
        const angle = (i * Math.PI) / 4;
        const ux = Math.cos(angle);
        const uy = Math.sin(angle);
        const proj = dx * ux + dy * uy;
        const perp = Math.abs(-dx * uy + dy * ux);
        if (proj >= rInner - 1 && proj <= rOuter + 1) {
          // Capsule distance for rounded ray caps
          const clampedProj = Math.max(rInner, Math.min(rOuter, proj));
          const capDist = Math.hypot(proj - clampedProj, perp);
          const rayAlpha = Math.max(0, Math.min(1, rayHalfWidth + 0.6 - capDist));
          if (rayAlpha > alpha) alpha = rayAlpha;
        }
      }

      const idx = (y * size + x) * 4;
      // Warm bright white/amber tint visible on both dark & light taskbars
      buf[idx] = 255;
      buf[idx + 1] = 236;
      buf[idx + 2] = 179;
      buf[idx + 3] = Math.round(alpha * 255);
    }
  }
  return buf;
}

// Build a valid multi-size ICO container embedding PNG frames
function encodeIco(pngEntries) {
  const count = pngEntries.length;
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0); // reserved
  header.writeUInt16LE(1, 2); // type = ICO
  header.writeUInt16LE(count, 4);

  const dirEntries = [];
  let offset = 6 + count * 16;
  for (const { size, data } of pngEntries) {
    const entry = Buffer.alloc(16);
    entry[0] = size >= 256 ? 0 : size;
    entry[1] = size >= 256 ? 0 : size;
    entry[2] = 0;
    entry[3] = 0;
    entry.writeUInt16LE(1, 4); // planes
    entry.writeUInt16LE(32, 6); // bpp
    entry.writeUInt32LE(data.length, 8);
    entry.writeUInt32LE(offset, 12);
    dirEntries.push(entry);
    offset += data.length;
  }

  return Buffer.concat([header, ...dirEntries, ...pngEntries.map((e) => e.data)]);
}

const png32 = encodePng(32, 32, renderSunIcon(32));
const png128 = encodePng(128, 128, renderSunIcon(128));
const png256 = encodePng(256, 256, renderSunIcon(256));

fs.writeFileSync(path.join(iconsDir, "32x32.png"), png32);
fs.writeFileSync(path.join(iconsDir, "128x128.png"), png128);
fs.writeFileSync(path.join(iconsDir, "128x128@2x.png"), png256);
fs.writeFileSync(path.join(iconsDir, "icon.png"), png256);
fs.writeFileSync(
  path.join(iconsDir, "icon.ico"),
  encodeIco([
    { size: 32, data: png32 },
    { size: 128, data: png128 },
    { size: 256, data: png256 },
  ])
);

console.log("Generated Twinkle-RS icons in", iconsDir);
