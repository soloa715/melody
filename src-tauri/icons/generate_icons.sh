#!/bin/bash
# Icon generation script for Melody
# Requires: imagemagick (convert), icnsutils (png2icns), imagemagick for ico

set -e

ICON_SVG="icon.svg"
OUTPUT_DIR="."

# Generate PNGs
echo "Generating PNG icons..."
convert -background none -density 300 "$ICON_SVG" -resize 32x32 "$OUTPUT_DIR/32x32.png"
convert -background none -density 300 "$ICON_SVG" -resize 128x128 "$OUTPUT_DIR/128x128.png"
convert -background none -density 300 "$ICON_SVG" -resize 256x256 "$OUTPUT_DIR/128x128@2x.png"

# Generate Windows ICO
echo "Generating Windows ICO..."
convert -background none -density 300 "$ICON_SVG" \
  -define icon:auto-resize=256,128,64,48,32,16 \
  "$OUTPUT_DIR/icon.ico"

# Generate macOS ICNS
echo "Generating macOS ICNS..."
mkdir -p "$OUTPUT_DIR/icon.iconset"
convert -background none -density 300 "$ICON_SVG" -resize 16x16 "$OUTPUT_DIR/icon.iconset/icon_16x16.png"
convert -background none -density 300 "$ICON_SVG" -resize 32x32 "$OUTPUT_DIR/icon.iconset/icon_16x16@2x.png"
convert -background none -density 300 "$ICON_SVG" -resize 32x32 "$OUTPUT_DIR/icon.iconset/icon_32x32.png"
convert -background none -density 300 "$ICON_SVG" -resize 64x64 "$OUTPUT_DIR/icon.iconset/icon_32x32@2x.png"
convert -background none -density 300 "$ICON_SVG" -resize 128x128 "$OUTPUT_DIR/icon.iconset/icon_128x128.png"
convert -background none -density 300 "$ICON_SVG" -resize 256x256 "$OUTPUT_DIR/icon.iconset/icon_128x128@2x.png"
convert -background none -density 300 "$ICON_SVG" -resize 256x256 "$OUTPUT_DIR/icon.iconset/icon_256x256.png"
convert -background none -density 300 "$ICON_SVG" -resize 512x512 "$OUTPUT_DIR/icon.iconset/icon_256x256@2x.png"
convert -background none -density 300 "$ICON_SVG" -resize 512x512 "$OUTPUT_DIR/icon.iconset/icon_512x512.png"
convert -background none -density 300 "$ICON_SVG" -resize 1024x1024 "$OUTPUT_DIR/icon.iconset/icon_512x512@2x.png"

iconutil -c icns "$OUTPUT_DIR/icon.iconset" -o "$OUTPUT_DIR/icon.icns"
rm -rf "$OUTPUT_DIR/icon.iconset"

echo "Done! Icons generated in $OUTPUT_DIR"