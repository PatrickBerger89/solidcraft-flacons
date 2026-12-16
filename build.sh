#!/usr/bin/env bash
# Construit le paquet du plugin Flacons / Bottles : flacons-<version>.zip, prêt pour
# SolidCraft › Préférences › Plugins › Installer.
# Il faut : rustup target add wasm32-unknown-unknown ; cargo install wasm-tools ; Python 3.
# Les compilations et le paquet vont dans le dossier cible de cargo (target, ou celui de
# CARGO_TARGET_DIR ou de .cargo/config.toml).
set -euo pipefail
cd "$(dirname "$0")"

TARGET=$(cargo metadata --format-version 1 --no-deps | python -I -c "import sys, json; print(json.load(sys.stdin)['target_directory'].replace(chr(92), '/'))")
VERSION=$(grep -m1 '^version' plugins/flacons/Cargo.toml | sed 's/.*"\(.*\)"/\1/')
STAGE="$TARGET/paquet/flacons"
ZIP="$TARGET/paquet/flacons-$VERSION.zip"

cargo test --quiet -p flacons
rm -rf "$STAGE" && mkdir -p "$STAGE/icons" "$STAGE/pictures"
cargo run --quiet -p flacons --example flacons-manifest > "$STAGE/plugin.json"
# Les chemins des sources de cargo (dans le dossier de l'utilisateur) sont remplacés par « cargo »
# dans le fichier du plugin, pour qu'il ne montre pas le nom de la session.
CARGO_DIR=${CARGO_HOME:-$(python -I -c "import os; print(os.path.join(os.path.expanduser('~'), '.cargo'))")}
RUSTFLAGS="--remap-path-prefix=$CARGO_DIR=cargo" cargo build --release --target wasm32-unknown-unknown -p flacons
wasm-tools component new "$TARGET/wasm32-unknown-unknown/release/flacons.wasm" -o "$STAGE/flacons.wasm"
wasm-tools validate "$STAGE/flacons.wasm"
cp plugins/flacons/icons/*.svg "$STAGE/icons/"
cp plugins/flacons/pictures/*.png "$STAGE/pictures/"
cp README.md "$STAGE/"
cp LICENSE-omicore "$STAGE/"
mkdir -p "$STAGE/tests" && cp plugins/flacons/tests/*.json "$STAGE/tests/"

rm -f "$ZIP"
python -I - "$STAGE" "$ZIP" <<'EOF'
import sys, zipfile
from pathlib import Path
stage, zip_path = Path(sys.argv[1]), sys.argv[2]
with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as z:
    for f in sorted(stage.rglob("*")):
        if f.is_file():
            z.write(f, f.relative_to(stage).as_posix())
EOF
echo "Paquet : $STAGE"
echo "Zip : $ZIP"
