// ICO file generator for Windows
// Run with: node generate_ico.mjs

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

// Read existing PNGs
const png32 = fs.readFileSync(path.join(__dirname, '32x32.png'));
const png128 = fs.readFileSync(path.join(__dirname, '128x128.png'));
const png256 = fs.readFileSync(path.join(__dirname, '128x128@2x.png'));

// ICO format: https://en.wikipedia.org/wiki/ICO_(file_format)
// ICONDIR (6 bytes) + ICONDIRENTRY[] (16 bytes each) + image data

function createICO() {
  // ICONDIR
  const iconDir = Buffer.alloc(6);
  iconDir.writeUInt16LE(0, 0);           // Reserved (0)
  iconDir.writeUInt16LE(1, 2);           // Type (1 = ICO)
  iconDir.writeUInt16LE(3, 4);           // Count (3 images)

  // ICONDIRENTRY for each image (16 bytes each)
  const entries = [];

  const images = [
    { width: 32, height: 32, data: png32 },
    { width: 128, height: 128, data: png128 },
    { width: 256, height: 256, data: png256 },
  ];

  let offset = 6 + images.length * 16; // After header and entries

  for (const img of images) {
    const entry = Buffer.alloc(16);
    entry[0] = img.width === 256 ? 0 : img.width;   // Width (0 = 256)
    entry[1] = img.height === 256 ? 0 : img.height; // Height (0 = 256)
    entry[2] = 0;   // Color count (0 = no palette)
    entry[3] = 0;   // Reserved
    entry.writeUInt16LE(1, 4);   // Color planes
    entry.writeUInt16LE(32, 6);  // Bits per pixel
    entry.writeUInt32LE(img.data.length, 8); // Size of image data
    entry.writeUInt32LE(offset, 12);       // Offset of image data
    entries.push(entry);
    offset += img.data.length;
  }

  return Buffer.concat([iconDir, ...entries, ...images.map(i => i.data)]);
}

const icoData = createICO();
fs.writeFileSync(path.join(__dirname, 'icon.ico'), icoData);
console.log('Created icon.ico');