#!/bin/bash
# Build script for Melody music client on Linux/macOS

set -e

BUILD_TYPE="${1:-release}"
RUN_AFTER_BUILD="${2:-false}"

echo "========================================"
echo "  Melody Music Client - Build Script"
echo "========================================"
echo ""

# Check prerequisites
echo "Checking prerequisites..."
command -v node >/dev/null 2>&1 || { echo "Node.js not found. Install from https://nodejs.org/"; exit 1; }
command -v npm >/dev/null 2>&1 || { echo "npm not found."; exit 1; }
command -v cargo >/dev/null 2>&1 || { echo "Rust/Cargo not found. Install from https://rustup.rs/"; exit 1; }
command -v cargo-tauri >/dev/null 2>&1 || { echo "Tauri CLI not found. Installing..."; cargo install tauri-cli@2; }

echo "Node.js: $(node --version)"
echo "npm: $(npm --version)"
echo "Rust: $(cargo --version)"
echo "Tauri: $(cargo tauri --version 2>&1 | grep -oE '[0-9]+\.[0-9]+\.[0-9]+')"
echo ""

# Install frontend dependencies
echo "Installing frontend dependencies..."
npm ci

# Build frontend
echo "Building frontend..."
npm run build

# Build Tauri app
echo "Building Tauri app ($BUILD_TYPE)..."
TAURI_ARGS=("build")
if [ "$BUILD_TYPE" = "debug" ]; then
    TAURI_ARGS+=("--debug")
fi

cargo tauri "${TAURI_ARGS[@]}"

echo ""
echo "========================================"
echo "  Build completed successfully!"
echo "========================================"
echo ""

# Show output locations
OUTPUT_DIR="src-tauri/target/$BUILD_TYPE/bundle"
if [ -d "$OUTPUT_DIR" ]; then
    echo "Output files:"
    find "$OUTPUT_DIR" -type f \( -name "*.exe" -o -name "*.msi" -o -name "*.deb" -o -name "*.AppImage" -o -name "*.dmg" -o -name "*.app" \) | while read -r file; do
        echo "  $file"
    done
fi

# Run after build if requested
if [ "$RUN_AFTER_BUILD" = "true" ]; then
    EXE_PATH="src-tauri/target/$BUILD_TYPE/melody"
    if [ -f "$EXE_PATH" ]; then
        echo "Running Melody..."
        "$EXE_PATH"
    else
        echo "Executable not found at $EXE_PATH"
    fi
fi