#!/bin/sh
# vendor.sh: the Rust crates of core/, as core/Cargo.lock names them, into vendor/
set -eu
cd "$(dirname "$0")/.."
cargo vendor --locked --quiet --manifest-path core/Cargo.toml vendor >/dev/null
