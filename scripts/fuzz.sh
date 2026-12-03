#!/bin/sh
# Run the deep deterministic provider/regex fuzz suite.
set -eu
exec cargo test --test fuzz -- --ignored --test-threads=1 --nocapture
