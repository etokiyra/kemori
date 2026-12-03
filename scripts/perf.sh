#!/bin/sh
# Run the opt-in performance budgets (release build, single-threaded).
set -eu
exec cargo test --release --test performance -- --ignored --test-threads=1 --nocapture
