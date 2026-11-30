#!/bin/bash

set -euo pipefail

DOCKERFILE="zdocker/Dockerfile.Arch"
NAME="cpmech/figsvg_arch"

docker build \
    -f "${DOCKERFILE}" \
    -t "${NAME}" \
    .

echo
echo "... SUCCESS: image ${NAME} created ..."
echo
