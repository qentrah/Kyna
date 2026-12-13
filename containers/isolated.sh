#!/bin/sh
# Compile a single core Kyna program from stdin in an ephemeral container.
set -eu
case "${1:-run}" in
    check|run) mode=${1:-run} ;;
    *) echo "usage: $0 [check|run] < program.ky" >&2; exit 2 ;;
esac
exec docker run --rm -i --pull=never --network=none --read-only \
    --cap-drop=ALL --security-opt=no-new-privileges --user=10001:10001 \
    --cpus=1 --memory=768m --memory-swap=768m --pids-limit=64 \
    --tmpfs /tmp:rw,exec,nosuid,nodev,size=256m,mode=1777 \
    --workdir=/tmp --entrypoint=/usr/bin/timeout kyna-isolated:local \
    --kill-after=2s 30s /bin/sh -ec 'cat > main.ky; exec ky "$1" main.ky' ky "$mode"
