#!/bin/sh
# macOS 原生版打包：默认 universal（Intel + Apple Silicon），并尽量用本机证书签名。
#
# 用法：
#   sh scripts/build-mac.sh              # universal .app + .dmg（默认）
#   sh scripts/build-mac.sh --host       # 仅编当前架构，适合本地快速验证
#   sh scripts/build-mac.sh --no-dmg     # 只生成 Piazza.app，不打 DMG
#
# 签名不是为了过 Gatekeeper（那需要 Developer ID + 公证），
# 而是为了让 TCC 认得「这是同一个 app」，更新或重装后不再重新索要权限。
set -eu
cd "$(dirname "$0")/.."

if [ "$(uname)" != "Darwin" ]; then
  echo "错误：build-mac.sh 只能在 macOS 上运行" >&2
  exit 1
fi

ARCH_MODE="universal"
MAKE_DMG="1"
for arg in "$@"; do
  case "$arg" in
    --universal) ARCH_MODE="universal" ;;
    --host) ARCH_MODE="host" ;;
    --no-dmg) MAKE_DMG="0" ;;
    -h|--help)
      echo "用法：sh scripts/build-mac.sh [--universal|--host] [--no-dmg]"
      exit 0
      ;;
    *)
      echo "未知参数：$arg" >&2
      exit 1
      ;;
  esac
done

VERSION="${PIAZZA_VERSION:-$(sed -n 's/^version = "\([^"]*\)"/\1/p' src-native/Cargo.toml | head -1)}"
if [ -z "$VERSION" ]; then
  echo "错误：无法从 src-native/Cargo.toml 读取版本号" >&2
  exit 1
fi

SIGN_ID="${APPLE_SIGNING_IDENTITY:-}"
if [ -z "$SIGN_ID" ]; then
  SIGN_ID=$(sh scripts/sign-identity.sh || true)
fi
if [ -n "$SIGN_ID" ]; then
  echo "使用签名身份：$SIGN_ID"
else
  SIGN_ID="-"
  echo "未找到可用证书，打包结果将是 ad-hoc 签名（TCC 授权会随构建失效）"
fi

if [ "$ARCH_MODE" = "universal" ]; then
  RUNTIME_TRIPLE="universal-apple-darwin"
  ARCH_LABEL="universal"
else
  HOST_ARCH="$(uname -m)"
  if [ "$HOST_ARCH" = "arm64" ]; then
    HOST_TRIPLE="aarch64-apple-darwin"
    ARCH_LABEL="aarch64"
  else
    HOST_TRIPLE="x86_64-apple-darwin"
    ARCH_LABEL="x64"
  fi
  RUNTIME_TRIPLE="$HOST_TRIPLE"
fi

PIAZZA_TARGET_TRIPLE="$RUNTIME_TRIPLE" node scripts/prepare-pi-runtime.mjs
PIAZZA_TARGET_TRIPLE="$RUNTIME_TRIPLE" node scripts/prepare-ocu-runtime.mjs

TARGET_DIR="${CARGO_TARGET_DIR:-src-native/target}"
APP="dist-native/Piazza.app"
rm -rf "$APP" dist-native/dmg-stage
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" dist-native/out

if [ "$ARCH_MODE" = "universal" ]; then
  cargo build --release --locked --manifest-path src-native/Cargo.toml --target aarch64-apple-darwin
  cargo build --release --locked --manifest-path src-native/Cargo.toml --target x86_64-apple-darwin
  lipo -create \
    "$TARGET_DIR/aarch64-apple-darwin/release/piazza-native" \
    "$TARGET_DIR/x86_64-apple-darwin/release/piazza-native" \
    -output "$APP/Contents/MacOS/Piazza"
else
  cargo build --release --locked --manifest-path src-native/Cargo.toml --target "$HOST_TRIPLE"
  cp "$TARGET_DIR/$HOST_TRIPLE/release/piazza-native" "$APP/Contents/MacOS/Piazza"
fi
chmod +x "$APP/Contents/MacOS/Piazza"

for name in pi-runtime ocu-runtime task-plan.ts ask-user-question.ts; do
  cp -R "src-native/resources/$name" "$APP/Contents/Resources/$name"
done
cp src-native/icons/icon.icns "$APP/Contents/Resources/icon.icns"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>zh_CN</string>
  <key>CFBundleDisplayName</key><string>Piazza</string>
  <key>CFBundleExecutable</key><string>Piazza</string>
  <key>CFBundleIconFile</key><string>icon.icns</string>
  <key>CFBundleIdentifier</key><string>com.piazza.app</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>Piazza</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict>
</plist>
EOF

xattr -cr "$APP" 2>/dev/null || true

# 先签内嵌可执行文件与原生动态库，再签外层 .app 包，确保 TCC 按 bundle id + 证书稳定识别。
for bin in \
  "$APP/Contents/Resources/ocu-runtime/ocu-overlay-helper" \
  "$APP/Contents/Resources/pi-runtime/bin/node"
do
  if [ -f "$bin" ]; then
    codesign --force --sign "$SIGN_ID" "$bin"
  fi
done
find "$APP/Contents/Resources" -type f \( -name '*.node' -o -name '*.dylib' -o -name '*.so' \) \
  -exec sh -eu -c 'sign="$1"; shift; for f in "$@"; do codesign --force --sign "$sign" "$f"; done' _ "$SIGN_ID" {} +
codesign --force --sign "$SIGN_ID" "$APP"

echo "已生成应用包：$APP"

if [ "$MAKE_DMG" = "1" ]; then
  mkdir -p dist-native/dmg-stage
  cp -R "$APP" dist-native/dmg-stage/
  ln -s /Applications dist-native/dmg-stage/Applications
  DMG="dist-native/out/Piazza_${VERSION}_${ARCH_LABEL}.dmg"
  rm -f "$DMG"
  hdiutil create -volname "Piazza" -srcfolder dist-native/dmg-stage -ov -format UDZO "$DMG"
  rm -rf dist-native/dmg-stage
  echo "已生成安装包：$DMG"
fi
