#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VENDOR="$ROOT/src-tauri/vendor/cactus/macos-arm64"
MODELS="$ROOT/src-tauri/resources/models"

NEEDLE_REPO="Cactus-Compute/cactus"
NEEDLE_REV="7a7cdaecce37d83bea9060a1b8be81daba02c00c" # engine 4.2.2, published 2026-11-29 (scripts/upstream/check.ts reads the NEEDLE_ names)
WHISTLE_REPO="Cactus-Compute/whistle"
WHISTLE_REV="b358ddadd89b7a713b5aa131f23032d3cca1b251" # weights 2.0.0
TEST_LLM_REPO="bartowski/SmolLM2-135M-Instruct-GGUF"
TEST_LLM_REV="09816acd5d99df7be770d85ea30822623dab342c"
TEST_WHISPER_REPO="ggerganov/whisper.cpp"
TEST_WHISPER_REV="5359861c739e955e79d9a303bcbc70fb988958b1"
TEST_VOICE_REPO="csukuangfj/speaker-embedding-models"
TEST_VOICE_REV="3b5eb92b942ace929e479b6987108d291438547f"
TEST_MODELS="$ROOT/src-tauri/tests/models"
SHERPA_VERSION="2.0.4"
SHERPA_ARCHIVE="sherpa-onnx-v$SHERPA_VERSION-osx-arm64-static-no-tts-lib"
SHERPA_SHA256="c59422852f4af8d8efbc797785b9e0c0b09c973b2fc01020b375f33b08e71d2c"
SHERPA_DIR="$ROOT/src-tauri/vendor/sherpa-onnx"

FILES=(
  "$NEEDLE_REPO $NEEDLE_REV releases/4.2.2/macos-arm64/libcactus.a $VENDOR/libcactus.a 752bbc33ebe4ddf0028d0aaec20f006800c79f90e96248aa888017823f4870d5"
  "$WHISTLE_REPO $WHISTLE_REV whistle.cact $MODELS/whistle.cact b6e02f048568ac5d01a2042556c658061e699acbc0aa2a1439f52f3d461dffeb"
  "$TEST_LLM_REPO $TEST_LLM_REV SmolLM2-135M-Instruct-Q4_K_M.gguf $TEST_MODELS/smollm2-135m-instruct-q4_k_m.gguf 2e8040ceae7815abe0dcb3540b9995eaa1fa0d2ca9e797d0a635ae4433c68c2d"
  "$TEST_WHISPER_REPO $TEST_WHISPER_REV ggml-tiny.en-q5_1.bin $TEST_MODELS/ggml-tiny.en-q5_1.bin c77c5766f1cef09b6b7d47f21b546cbddd4157886b3b5d6d4f709e91e66c7c2b"
  "$TEST_VOICE_REPO $TEST_VOICE_REV 3dspeaker_speech_campplus_sv_en_voxceleb_16k.onnx $TEST_MODELS/campplus-en-voxceleb-16k.onnx 98daf9bcf1c8abf3db374fec4c27a5eda7c58705bb3f180d057b085a72a88bb5"
)

if [[ "$(uname -s)" != "Darwin" || "$(uname -m)" != "arm64" ]]; then
  echo "Only macOS on Apple Silicon is supported so far." >&2
  exit 1
fi

for entry in "${FILES[@]}"; do
  read -r repo rev remote local expected <<<"$entry"
  if [[ -f "$local" ]] && [[ "$(shasum -a 256 "$local" | cut -d' ' -f1)" == "$expected" ]]; then
    echo "ok       $local"
    continue
  fi
  mkdir -p "$(dirname "$local")"
  echo "fetching $repo/$remote"
  curl -fsSL --retry 3 -o "$local.tmp" "https://huggingface.co/$repo/resolve/$rev/$remote"
  actual="$(shasum -a 256 "$local.tmp" | cut -d' ' -f1)"
  if [[ "$actual" != "$expected" ]]; then
    rm -f "$local.tmp"
    echo "Checksum mismatch for $remote: expected $expected, got $actual" >&2
    exit 1
  fi
  mv "$local.tmp" "$local"
  echo "ok       $local"
done

sherpa_archive="$SHERPA_DIR/$SHERPA_ARCHIVE.tar.bz2"
sherpa_lib="$SHERPA_DIR/macos-arm64/lib"
if [[ -f "$sherpa_archive" && -f "$sherpa_lib/libonnxruntime.a" ]] &&
  [[ "$(shasum -a 256 "$sherpa_archive" | cut -d' ' -f1)" == "$SHERPA_SHA256" ]]; then
  echo "ok       $sherpa_lib"
else
  mkdir -p "$SHERPA_DIR"
  echo "fetching sherpa-onnx $SHERPA_VERSION"
  curl -fsSL --retry 3 -o "$sherpa_archive.tmp" \
    "https://github.com/k2-fsa/sherpa-onnx/releases/download/v$SHERPA_VERSION/$SHERPA_ARCHIVE.tar.bz2"
  actual="$(shasum -a 256 "$sherpa_archive.tmp" | cut -d' ' -f1)"
  if [[ "$actual" != "$SHERPA_SHA256" ]]; then
    rm -f "$sherpa_archive.tmp"
    echo "Checksum mismatch for $SHERPA_ARCHIVE.tar.bz2: expected $SHERPA_SHA256, got $actual" >&2
    exit 1
  fi
  mv "$sherpa_archive.tmp" "$sherpa_archive"
  rm -rf "$SHERPA_DIR/macos-arm64"
  mkdir -p "$SHERPA_DIR/macos-arm64"
  tar -xjf "$sherpa_archive" -C "$SHERPA_DIR/macos-arm64" --strip-components 1 "$SHERPA_ARCHIVE/lib"
  echo "ok       $sherpa_lib"
fi

"$ROOT/scripts/build-whisper.sh"
