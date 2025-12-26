#!/bin/sh
# Add default route via gateway if GATEWAY env is set
[ -n "$GATEWAY" ] && ip route add default via "$GATEWAY" 2>/dev/null || true
exec "$@"
