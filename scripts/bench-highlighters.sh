#!/bin/sh
# Measure the hand-written highlighter throughput (release build).
set -eu
exec cargo run --release --quiet --example highlight_bench
