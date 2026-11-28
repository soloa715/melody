// ICNS file generator for macOS (basic implementation)
// Run with: node generate_icns.mjs

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

// Read existing PNGs
const png16 = fs.readFileSync(path.join(__dirname, '32x32.png'));  // Will use 32x32 as 16x16
const png32 = fs.readFileSync(path.join(__dirname, '32x32.png'));
const png64 = fs.readFileSync(path.join(__dirname, '128x128.png')); // Will use 128x128 as 64x64
const png128 = fs.readFileSync(path.join(__dirname, '128x128.png'));
const png256 = fs.readFileSync(path.join(__dirname, '128x128@2x.png'));
const png512 = fs.readFileSync(path.join(__dirname, '128x128@2x.png')); // Will use 256x256 as 512x512
const png1024 = fs.readFileSync(path.join(__dirname, '128x128@2x.png')); // Will use 256x256 as 1024x1024

// ICNS format: https://developer.apple.com/library/archive/documentation/GraphicsAnimation/Conceptual/IconDrawing/Articles/IconTypes.html
// File header (8 bytes) + icon entries

function createICNS() {
  // ICNS header
  const header = Buffer.alloc(8);
  header.write('icns', 0, 4, 'ascii');  // Magic
  // File size will be written later

  // Icon types and data
  // We'll use PNG format for all (type 'png ')
  const icons = [
    { type: 'icp4', data: png16 },   // 16x16 @1x (is32)
    { type: 'icp5', data: png32 },   // 16x16 @2x (is64)
    { type: 'icp6', data: png64 },   // 32x32 @2x (is128)
    { type: 'ic07', data: png128 },  // 128x128 @1x (it32)
    { type: 'ic08', data: png256 },  // 256x256 @1x (ic08)
    { type: 'ic09', data: png512 },  // 512x512 @1x (ic09)
    { type: 'ic10', data: png1024 }, // 1024x1024 @1x (ic10)
    { type: 'ic11', data: png32 },   // 32x32 @1x (ic11)
    { type: 'ic12', data: png64 },   // 64x64 @1x (ic12)
    { type: 'ic13', data: png128 },  // 128x128 @2x (ic13)
    { type: 'ic14', data: png256 },  // 256x256 @2x (ic14)
  ];

  // Calculate total size
  let totalSize = 8; // header
  for (const icon of icons) {
    totalSize += 8 + icon.data.length; // type (4) + size (4) + data
  }

  // Write header with total size
  header.writeUInt32BE(totalSize, 4);

  // Build entries
  const entries = [];
  for (const icon of icons) {
    const typeBuf = Buffer.from(icon.type, 'ascii');
    const sizeBuf = Buffer.alloc(4);
    sizeBuf.writeUInt32BE(8 + icon.data.length);
    entries.push(typeBuf, sizeBuf, icon.data);
  }

  return Buffer.concat([header, ...entries]);
}

const icnsData = createICNS();
fs.writeFileSync(path.join(__dirname, 'icon.icns'), icnsData);
console.log('Created icon.icns');