#!/bin/bash

set -e

BIN="$(cd "$(dirname "$0")" ; pwd)"
PROJECT_DIR="$(dirname "${BIN}")"
PROJECT="$(basename "${PROJECT_DIR}")"

COLOR='always'
if [[ ".$1" == '.--color' ]]
then
  COLOR="$2"
  shift 2
fi

RUST_LOG='debug'
if [[ ".$1" == '.--trace' ]]
then
  RUST_LOG=trace
  shift
fi
export RUST_LOG
export RUST_BACKTRACE=1

mkdir -p "${PROJECT_DIR}/tmp"

CRATE="$(basename "$(pwd)")"
QUALIFIER="${PROJECT}"
if [[ ".${CRATE}" != ".${PROJECT}" ]]
then
  QUALIFIER="${QUALIFIER}-${CRATE}"
fi

cargo --color "${COLOR}" test -- --test-threads 1 --nocapture "$@" 2>&1 | tee ~/tmp/"cargo-test-${QUALIFIER}.log"
