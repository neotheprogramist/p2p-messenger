#!/bin/sh
# Full Cone NAT setup - auto-detects interfaces
set -e

# Find internet interface (10.x.x.x) and home interface (192.168.x.x)
for iface in eth0 eth1 eth2; do
    ip_addr=$(ip -4 addr show "$iface" 2>/dev/null | awk '/inet / {print $2}' | cut -d/ -f1)
    case "$ip_addr" in
        10.*) INET_IF="$iface" ;;
        192.168.*) HOME_IF="$iface" ;;
    esac
done

if [ -z "$INET_IF" ] || [ -z "$HOME_IF" ]; then
    echo "ERROR: Could not detect interfaces (INET=$INET_IF, HOME=$HOME_IF)"
    exit 1
fi

echo "NAT: $HOME_IF -> $INET_IF"

# Full Cone NAT
iptables -t nat -A POSTROUTING -o "$INET_IF" -j MASQUERADE
iptables -A FORWARD -i "$INET_IF" -o "$HOME_IF" -j ACCEPT
iptables -A FORWARD -i "$HOME_IF" -o "$INET_IF" -j ACCEPT

exec "$@"
