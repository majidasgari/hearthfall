#!/bin/sh
# Builds Hearthfall in release mode and packages a Linux tar.gz under dist/.
# Usage: sh packaging/package.sh   (safe to re-run; stale staging is removed)
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"

cargo build --release

DIST="$ROOT/dist"
STAGE="$DIST/hearthfall-linux"
rm -rf "$STAGE"
mkdir -p "$STAGE"

# Client binary is installed as `hearthfall`.
cp "$ROOT/target/release/hf_client" "$STAGE/hearthfall"

# Relay server and headless tools.
for bin in hf_server gen_assets sim_bench replay_verify ai_match; do
    cp "$ROOT/target/release/$bin" "$STAGE/$bin"
done

cp -R "$ROOT/assets" "$STAGE/assets"
cp -R "$ROOT/docs" "$STAGE/docs"
cp "$ROOT/README.md" "$STAGE/README.md"

cat > "$STAGE/run.sh" <<'EOF'
#!/bin/sh
# Launches Hearthfall from the directory it was installed in.
set -eu
DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$DIR"
exec ./hearthfall "$@"
EOF
chmod +x "$STAGE/run.sh"

tar czf "$DIST/hearthfall-linux.tar.gz" -C "$DIST" hearthfall-linux
echo "packaged $DIST/hearthfall-linux.tar.gz"
