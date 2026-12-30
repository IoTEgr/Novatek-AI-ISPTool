#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

SKIP_BUILD=0
for arg in "$@"; do
  case "$arg" in
    --skip-build) SKIP_BUILD=1 ;;
    *)
      echo "未知参数: $arg" >&2
      echo "用法: $0 [--skip-build]" >&2
      exit 1
      ;;
  esac
done

VERSION="$(python3 -c '
import tomllib
with open("Cargo.toml", "rb") as f:
    print(tomllib.load(f)["package"]["version"])
' 2>/dev/null || awk -F'"' '/^version[[:space:]]*=/{print $2; exit}' Cargo.toml)"

PKG_NAME="Novatek-AI-ISPTool-v${VERSION}"
ZIP_PATH="$ROOT/${PKG_NAME}.zip"
TARGET="x86_64-pc-windows-msvc"

if [ "$SKIP_BUILD" -eq 0 ]; then
  if [ -f "$HOME/.cargo/env" ]; then
    # shellcheck source=/dev/null
    source "$HOME/.cargo/env"
  fi
  if command -v cargo-xwin >/dev/null 2>&1; then
    cargo xwin build --release --target "$TARGET" \
      --xwin-arch x86_64 --xwin-version 17 --xwin-sdk-version 10.0.22621
  else
    cargo build --release --target "$TARGET"
  fi
  cp "$ROOT/target/${TARGET}/release/Novatek-AI-ISPTool.exe" "$ROOT/dist/Novatek-AI-ISPTool.exe"
fi

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
OUT_DIR="$STAGE/$PKG_NAME"
mkdir -p "$OUT_DIR"

for f in Novatek-AI-ISPTool.exe AI_GUIDE.md PARAMS_REFERENCE.md "使用说明.txt"; do
  if [ ! -f "$ROOT/dist/$f" ]; then
    echo "缺少文件: dist/$f" >&2
    exit 1
  fi
  cp "$ROOT/dist/$f" "$OUT_DIR/"
done

if [ -f "$ROOT/dist/ffmpeg.exe" ]; then
  cp "$ROOT/dist/ffmpeg.exe" "$OUT_DIR/"
  if [ -f "$ROOT/dist/ffmpeg-LICENSE.txt" ]; then
    cp "$ROOT/dist/ffmpeg-LICENSE.txt" "$OUT_DIR/"
  fi
else
  echo "警告: dist/ffmpeg.exe 不存在，生成的压缩包将不含 ffmpeg.exe" >&2
fi

# 移除旧的同名包，使用 Python zipfile 打包（UTF-8 文件名兼容 Windows）
rm -f "$ZIP_PATH"
python3 - "$STAGE" "$PKG_NAME" "$ZIP_PATH" <<'EOF'
import os, sys, zipfile
stage, pkg, zip_path = sys.argv[1], sys.argv[2], sys.argv[3]
src_dir = os.path.join(stage, pkg)
with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
    for root, _, files in os.walk(src_dir):
        for fn in sorted(files):
            full = os.path.join(root, fn)
            arc = os.path.relpath(full, stage)
            zf.write(full, arc)
print(f"已生成 Windows 分发包: {zip_path}")
with zipfile.ZipFile(zip_path, "r") as zf:
    for info in zf.infolist():
        print(f"  {info.file_size:>11}  {info.filename}")
EOF
ls -lh "$ZIP_PATH"
