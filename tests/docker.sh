#!/bin/bash
set -euo pipefail
name="replyforge-test-${RANDOM}-$$"
volume=$(docker volume create)
cleanup(){
  docker rm -f "$name" >/dev/null 2>&1 || true
  docker volume rm "$volume" >/dev/null
}
trap cleanup EXIT
start(){
  docker run -d --name "$name" -v "$volume:/data" -e SETUP_CODE=12345678901234567890123456789012 -e PORT=8310 -e ALLOW_SIGNUP="$1" -p 127.0.0.1:8310:8310 replyforge:test
  curl -fsS --retry 10 --retry-all-errors --retry-delay 1 http://127.0.0.1:8310/api/health
  docker exec "$name" grep -Eq '^Uid:[[:space:]]+10001[[:space:]]' /proc/1/status
}
account='{"email":"smoke@example.test","password":"docker-fixture-123"}'
start false
test "$(curl -sS -o /dev/null -w '%{http_code}' --json "$account" http://127.0.0.1:8310/api/auth/signup)" = 403
invite='{"email":"smoke@example.test","password":"docker-fixture-123","setup":"12345678901234567890123456789012"}'
curl -fsS -o /dev/null --json "$invite" http://127.0.0.1:8310/api/auth/signup
docker stop -t 2 "$name"
docker rm "$name"
start false
curl -fsS -o /dev/null --json "$account" http://127.0.0.1:8310/api/auth/login
test "$(curl -sS -o /dev/null -w '%{http_code}' --json "$account" http://127.0.0.1:8310/api/auth/signup)" = 403
test "$(curl -sS -o /dev/null -w '%{http_code}' --json "${invite/smoke/second}" http://127.0.0.1:8310/api/auth/signup)" = 403
echo 'Docker port, non-root runtime, persistent login and registration lockdown passed'
