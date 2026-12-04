#!/usr/bin/env bash
# Checks the workspace rules the compiler can't enforce (ADR-0003):
#   1. seeker-core stays pure: no async runtime, network, filesystem, process, clock or gRPC code.
#   2. The coordinator and worker modules never import each other.
# Run from anywhere: scripts/check-architecture.sh
set -euo pipefail

cd "$(dirname "$0")/.."
failed=0

# Searches Rust source, skipping comment lines. Prints file:line:text for each match.
search_code() {
  local pattern="$1"
  shift
  grep -rnHE "$pattern" "$@" | grep -vE '^[^:]+:[0-9]+:[[:space:]]*//' || true
}

fail() {
  echo "FAIL: $*" >&2
  failed=1
}

# 1a. Dependencies of seeker-core. These crates do I/O, run async code, or are the protocol layer.
banned_crates='^(tokio|async-std|smol|mio|socket2|hyper|h2|tonic|prost|reqwest|rustls|rusqlite|libsqlite3-sys|wgpu|seeker-protocol|seeker)$'
core_deps=$(cargo tree --quiet --package seeker-core --edges normal --prefix none --format '{p}')
while read -r name _; do
  if [[ "$name" =~ $banned_crates ]]; then
    fail "seeker-core depends on '$name'"
  fi
done <<<"$core_deps"

# 1b. Standard library I/O and clocks in seeker-core. Code that needs the time takes it as an argument.
banned_std='std::(fs|net|process|thread|env)\b|(SystemTime|Instant)::now'
matches=$(search_code "$banned_std" crates/seeker-core/src)
if [[ -n "$matches" ]]; then
  fail "seeker-core uses I/O or a clock from std:"$'\n'"$matches"
fi

# 2. The coordinator and worker never import each other.
check_no_import() {
  local from="$1" to="$2"
  local files=()
  [[ -f "crates/seeker/src/$from.rs" ]] && files+=("crates/seeker/src/$from.rs")
  [[ -d "crates/seeker/src/$from" ]] && files+=("crates/seeker/src/$from")
  ((${#files[@]})) || return 0
  local pattern="(crate|super)::$to\b|crate::\{[^}]*\b$to\b"
  local matches
  matches=$(search_code "$pattern" "${files[@]}")
  if [[ -n "$matches" ]]; then
    fail "$from imports $to:"$'\n'"$matches"
  fi
}
check_no_import coordinator worker
check_no_import worker coordinator

if ((failed)); then
  exit 1
fi
echo "Architecture checks passed."
