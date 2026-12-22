#!/bin/sh
set -eu
umask 077
export BIND="${BIND:-0.0.0.0:${PORT:-8000}}"
if [ "$(id -u)" = 0 ]; then
    # A newly attached persistent disk can be owned by root.
    chown 10001:10001 /data
    exec setpriv --reuid=10001 --regid=10001 --clear-groups --no-new-privs /usr/local/bin/replyforge
fi
exec /usr/local/bin/replyforge
