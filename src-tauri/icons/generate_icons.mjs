// Simple PNG icon generator for Tauri - creates minimal valid PNG files
// Run with: node generate_icons.mjs

import fs from 'fs';
import path from 'path';
import { deflateSync } from 'zlib';
import { fileURLToPath } from 'url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

// Simple CRC32
function crc32(buf) {
  const table = [];
  for (let i = 0; i < 256; i++) {
    let c = i;
    for (let j = 0; j < 8; j++) {
      c = (c & 1) ? (0xEDB88320 ^ (c >>> 1)) : (c >>> 1);
    }
    table[i] = c;
  }
  let crc = 0xFFFFFFFF;
  for (let i = 0; i < buf.length; i++) {
    crc = table[(crc ^ buf[i]) & 0xFF] ^ (crc >>> 8);
  }
  return (crc ^ 0xFFFFFFFF) >>> 0;
}

// Create a simple PNG with given dimensions
function createStyledPNG(width, height) {
  // PNG signature
  const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

  // Helper to create chunk
  function chunk(type, data) {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const typeBuf = Buffer.from(type);
    const crc = crc32(Buffer.concat([typeBuf, data]));
    const crcBuf = Buffer.alloc(4);
    crcBuf.writeUInt32BE(crc);
    return Buffer.concat([len, typeBuf, data, crcBuf]);
  }

  // Colors
  const bgColor = [0x0d, 0x0d, 0x1a, 0xff];      // Dark background
  const accentColor = [0x00, 0xd9, 0xff, 0xff];  // Cyan accent
  const accent2Color = [0xaa, 0x00, 0xff, 0xff]; // Purple accent

  // IHDR chunk
  const ihdrData = Buffer.alloc(13);
  ihdrData.writeUInt32BE(width, 0);
  ihdrData.writeUInt32BE(height, 4);
  ihdrData[8] = 8;  // bit depth
  ihdrData[9] = 6;  // color type: truecolor with alpha
  ihdrData[10] = 0; // compression
  ihdrData[11] = 0; // filter
  ihdrData[12] = 0; // interlace

  // IDAT chunk - gradient background with centered accent
  const rowSize = width * 4 + 1; // +1 for filter byte
  const imageData = Buffer.alloc(rowSize * height);
  const centerSize = Math.floor(Math.min(width, height) * 0.5);
  const startX = Math.floor((width - centerSize) / 2);
  const startY = Math.floor((height - centerSize) / 2);
  const radius = centerSize / 2;

  for (let y = 0; y < height; y++) {
    imageData[y * rowSize] = 0; // filter type 0 (none)
    for (let x = 0; x < width; x++) {
      const offset = y * rowSize + 1 + x * 4;

      // Background gradient
      const t = y / height;
      const bgR = Math.floor(bgColor[0] * (1 - t * 0.3));
      const bgG = Math.floor(bgColor[1] * (1 - t * 0.3));
      const bgB = Math.floor(bgColor[2] * (1 - t * 0.3));

      // Check if in center circle/rounded square
      const dx = x - width / 2;
      const dy = y - height / 2;
      const dist = Math.sqrt(dx * dx + dy * dy);

      if (dist < radius) {
        // Inside center area - gradient from cyan to purple
        const angle = Math.atan2(dy, dx);
        const normAngle = (angle + Math.PI) / (2 * Math.PI);
        const r = Math.floor(accentColor[0] * (1 - normAngle) + accent2Color[0] * normAngle);
        const g = Math.floor(accentColor[1] * (1 - normAngle) + accent2Color[1] * normAngle);
        const b = Math.floor(accentColor[2] * (1 - normAngle) + accent2Color[2] * normAngle);

        // Soft edge
        const edgeFade = 1 - Math.max(0, (dist - radius + 4) / 8);
        const alpha = Math.floor(255 * edgeFade);

        imageData[offset] = r;
        imageData[offset + 1] = g;
        imageData[offset + 2] = b;
        imageData[offset + 3] = alpha;
      } else {
        // Background
        imageData[offset] = bgR;
        imageData[offset + 1] = bgG;
        imageData[offset + 2] = bgB;
        imageData[offset + 3] = 255;
      }
    }
  }

  const compressed = deflateSync(imageData);

  // IEND chunk
  const iendData = Buffer.alloc(0);

  return Buffer.concat([
    signature,
    chunk('IHDR', ihdrData),
    chunk('IDAT', compressed),
    chunk('IEND', iendData)
  ]);
}

// Generate icons
const outputDir = __dirname;
const sizes = [
  { name: '32x32.png', size: 32 },
  { name: '128x128.png', size: 128 },
  { name: '128x128@2x.png', size: 256 },
];

for (const { name, size } of sizes) {
  const png = createStyledPNG(size, size);
  fs.writeFileSync(path.join(outputDir, name), png);
  console.log(`Created ${name} (${size}x${size})`);
}

console.log('All PNG icons generated!');