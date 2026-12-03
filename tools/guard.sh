#!/bin/bash
# Usage: tools/guard.sh 2000 60 target/release/forge look scene.luau   (Mac has 16 GB RAM; a runaway build froze it on 2026-12-04)
# guard.sh MAX_MB TIMEOUT_S cmd...   -> runs cmd, kills its whole process group if RSS > MAX_MB or time > TIMEOUT_S
MAX=$1; TO=$2; shift 2
set -m
"$@" &
PID=$!
START=$(date +%s); PEAK=0
while kill -0 $PID 2>/dev/null; do
  # sum RSS (KB) of the process and its children
  RSS=$(ps -o rss= -g $(ps -o pgid= -p $PID | tr -d ' ') 2>/dev/null | awk '{s+=$1} END{print s+0}')
  [ "$RSS" -gt "$PEAK" ] && PEAK=$RSS
  if [ $((RSS/1024)) -gt $MAX ]; then kill -9 -$PID 2>/dev/null; wait $PID 2>/dev/null; echo "GUARD: killed, RSS $((RSS/1024)) MB > $MAX MB" >&2; echo "GUARD_PEAK_MB=$((PEAK/1024))" >&2; exit 137; fi
  if [ $(( $(date +%s) - START )) -gt $TO ]; then kill -9 -$PID 2>/dev/null; wait $PID 2>/dev/null; echo "GUARD: killed, over ${TO}s" >&2; echo "GUARD_PEAK_MB=$((PEAK/1024))" >&2; exit 124; fi
  sleep 0.05
done
wait $PID; RC=$?
echo "GUARD_PEAK_MB=$((PEAK/1024))" >&2
exit $RC
