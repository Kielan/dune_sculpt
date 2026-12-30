#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
exec cargo run --release --manifest-path backend-rust/Cargo.toml
