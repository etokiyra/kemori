#!/bin/sh
# Live debug-adapter matrix. Missing runtimes/adapters skip themselves.
set -eu
exec cargo test --test optional_debug -- --ignored --test-threads=1 --nocapture
