// Simple PNG icon generator for Tauri - creates minimal valid PNG files
// Run with: node generate_icons.js

const fs = require('fs');
const path = require('path');

// Create a simple PNG with given dimensions and color
function createPNG(width, height, color = [0x0d, 0x0d, 0x1a, 0xff]) {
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

  // IHDR chunk
  const ihdrData = Buffer.alloc(13);
  ihdrData.writeUInt32BE(width, 0);
  ihdrData.writeUInt32BE(height, 4);
  ihdrData[8] = 8; // bit depth
  ihdrData[9] = 6; // color type: truecolor with alpha
  ihdrData[10] = 0; // compression
  ihdrData[11] = 0; // filter
  ihdrData[12] = 0; // interlace

  // IDAT chunk - simple solid color
  const rowSize = width * 4 + 1; // +1 for filter byte
  const imageData = Buffer.alloc(rowSize * height);
  for (let y = 0; y < height; y++) {
    imageData[y * rowSize] = 0; // filter type 0 (none)
    for (let x = 0; x < width; x++) {
      const offset = y * rowSize + 1 + x * 4;
      imageData[offset] = color[0];
      imageData[offset + 1] = color[1];
      imageData[offset + 2] = color[2];
      imageData[offset + 3] = color[3];
    }
  }

  const zlib = require('zlib');
  const compressed = zlib.deflateSync(imageData);

  // IEND chunk
  const iendData = Buffer.alloc(0);

  return Buffer.concat([
    signature,
    chunk('IHDR', ihdrData),
    chunk('IDAT', compressed),
    chunk('IEND', iendData)
  ]);
}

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

// Generate icons
const outputDir = __dirname;
const sizes = [
  { name: '32x32.png', size: 32 },
  { name: '128x128.png', size: 128 },
  { name: '128x128@2x.png', size: 256 },
];

// Dark background color (from our theme)
const bgColor = [0x0d, 0x0d, 0x1a, 0xff];
// Accent color for a small indicator
const accentColor = [0x00, 0xd9, 0xff, 0xff];

for (const { name, size } of sizes) {
  const png = createPNG(size, size, bgColor);
  fs.writeFileSync(path.join(outputDir, name), png);
  console.log(`Created ${name} (${size}x${size})`);
}

// Create a slightly nicer 128x128 with a centered accent square
function createStyledPNG(width, height) {
  const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

  function chunk(type, data) {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const typeBuf = Buffer.from(type);
    const crc = crc32(Buffer.concat([typeBuf, data]));
    const crcBuf = Buffer.alloc(4);
    crcBuf.writeUInt32BE(crc);
    return Buffer.concat([len, typeBuf, data, crcBuf]);
  }

  const ihdrData = Buffer.alloc(13);
  ihdrData.writeUInt32BE(width, 0);
  ihdrData.writeUInt32BE(height, 4);
  ihdrData[8] = 8;
  ihdrData[9] = 6;
  ihdrData[10] = 0;
  ihdrData[11] = 0;
  ihdrData[12] = 0;

  const rowSize = width * 4 + 1;
  const imageData = Buffer.alloc(rowSize * height);
  const centerSize = Math.floor(Math.min(width, height) * 0.4);
  const startX = Math.floor((width - centerSize) / 2);
  const startY = Math.floor((height - centerSize) / 2);

  for (let y = 0; y < height; y++) {
    imageData[y * rowSize] = 0;
    for (let x = 0; x < width; x++) {
      const offset = y * rowSize + 1 + x * 4;
      if (x >= startX && x < startX + centerSize && y >= startY && y < startY + centerSize) {
        // Draw a rounded-ish accent square
        const dx = Math.abs(x - (startX + centerSize / 2));
        const dy = Math.abs(y - (startY + centerSize / 2));
        const dist = Math.max(dx, dy);
        if (dist < centerSize / 2 - 2) {
          imageData[offset] = accentColor[0];
          imageData[offset + 1] = accentColor[1];
          imageData[offset + 2] = accentColor[2];
          imageData[offset + 3] = accentColor[3];
        } else {
          imageData[offset] = bgColor[0];
          imageData[offset + 1] = bgColor[1];
          imageData[offset + 2] = bgColor[2];
          imageData[offset + 3] = bgColor[3];
        }
      } else {
        imageData[offset] = bgColor[0];
        imageData[offset + 1] = bgColor[1];
        imageData[offset + 2] = bgColor[2];
        imageData[offset + 3] = bgColor[3];
      }
    }
  }

  const zlib = require('zlib');
  const compressed = zlib.deflateSync(imageData);

  return Buffer.concat([
    signature,
    chunk('IHDR', ihdrData),
    chunk('IDAT', compressed),
    chunk('IEND', Buffer.alloc(0))
  ]);
}

const styled128 = createStyledPNG(128, 128);
fs.writeFileSync(path.join(outputDir, '128x128.png'), styled128);
console.log('Created styled 128x128.png');

const styled256 = createStyledPNG(256, 256);
fs.writeFileSync(path.join(outputDir, '128x128@2x.png'), styled256);
console.log('Created styled 128x128@2x.png');

const styled32 = createStyledPNG(32, 32);
fs.writeFileSync(path.join(outputDir, '32x32.png'), styled32);
console.log('Created styled 32x32.png');

console.log('All PNG icons generated!');