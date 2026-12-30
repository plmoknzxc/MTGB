#!/bin/sh
set -eu

server_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$server_dir"

sa_worker="$server_dir/MTGBServer_Data/StreamingAssets/SaRuntime/mtgb-sa"
if [ ! -f "$sa_worker" ]; then
    echo "Missing SA worker at $sa_worker" >&2
    exit 1
fi
if [ ! -x "$sa_worker" ]; then
    chmod u+x "$sa_worker"
fi

if [ -f "$sa_worker-relay" ] && [ ! -x "$sa_worker-relay" ]; then
    chmod u+x "$sa_worker-relay"
fi

exec "$server_dir/MTGBServer" -batchmode -nographics -mtgb-server "$@"
