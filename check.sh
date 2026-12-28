#!/usr/bin/env bash
cd "$(dirname "$0")" || exit

failed=0
cargo run --quiet --locked -p crate-rules || failed=1
cargo fmt --all --check || failed=1
# DOCS_RS makes `sdl3-sys` skip building SDL, which can only be built on the system it's for.
DOCS_RS=1 cargo clippy --workspace --all-targets --all-features --locked \
  --target aarch64-apple-darwin --target x86_64-unknown-linux-gnu -- -D warnings || failed=1
cargo test --workspace --locked || failed=1
python3 .claude/skills/learn/test_contents.py || failed=1
exit "$failed"
