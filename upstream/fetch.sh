#!/bin/sh
set -eu
cd "$(dirname "$0")"
curl -fLSs https://doua.prabi.fr/software/seaview_data/seaview.tar.gz -o seaview.tar.gz
echo "b4bf58401e30814382c825b13a4c3eea8ca29c314ed5c4a1f43459b78ed6f98b  seaview.tar.gz" | shasum -a 256 -c -
tar -xzf seaview.tar.gz
