#!/usr/bin/env bash
# Compila el motor de física (Rust → WebAssembly) y lo incrusta en index.html.
# Requisitos: Rust y el objetivo wasm32 (rustup target add wasm32-unknown-unknown).
set -euo pipefail
cd "$(dirname "$0")"
cargo test --manifest-path sim/Cargo.toml --quiet
cargo build --manifest-path sim/Cargo.toml --release --target wasm32-unknown-unknown --quiet
python3 - <<'EOF'
import base64, re
wasm = base64.b64encode(open('sim/target/wasm32-unknown-unknown/release/forja_sim.wasm', 'rb').read()).decode()
html = open('index.html').read()
new, n = re.subn(r'/\*WASM\*/".*?"/\*WASM\*/', '/*WASM*/"' + wasm + '"/*WASM*/', html, count=1, flags=re.S)
assert n == 1, 'no encontré el marcador /*WASM*/ en index.html'
open('index.html', 'w').write(new)
print(f'Motor incrustado en index.html ({len(wasm) * 3 // 4 // 1024} KB de WebAssembly)')
EOF
