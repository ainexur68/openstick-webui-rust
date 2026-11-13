#!/bin/sh
# OpenStick Console: vpnc-script wrapper for the OpenConnect page.
# Installed to /usr/local/lib/openstick-openconnect/vpnc-wrapper by the console.
#
# Called by openconnect as the --script (reason=connect, disconnect, ...), by the
# systemd unit (preflight, stop) and by the console (lan-ifaces).
#
# Routing scope (OC_ROUTE_SELF in the profile's .env file):
#   0  LAN only. The stick's own traffic and default route are untouched. Packets
#      arriving from NetworkManager "shared" interfaces (USB, hotspot) are sent to
#      a dedicated routing table through the tunnel by "ip rule iif <lan>". Their
#      DNS (port 53) is DNAT'ed to the VPN pushed DNS server.
#   1  Stick and LAN. Plain vpnc-script behaviour (default route, resolv.conf).
#
# Everything this script adds is removed by "cleanup" (rules, table, nft table).

PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
CONF_DIR=/etc/openstick/openconnect
STATE_DIR=/run/openstick-openconnect
VPNC=${OC_VPNC_SCRIPT:-/usr/share/vpnc-scripts/vpnc-script}
TABLE=7743
PRIO_LOCAL=8000
PRIO_VPN=8100
NFT_TABLE=openstick_openconnect
TUN=${TUNDEV:-ocvpn0}
# Modules that this feature may load and that no other component of the stick uses.
UNLOAD_CANDIDATES="nft_nat tun"

log() { echo "openstick-openconnect: $*" >&2; }

# NetworkManager connections with ipv4.method=shared are the LAN side.
# $CONF_DIR/lan-ifaces.override (whitespace separated names) is a TEST ONLY hook
# that adds interfaces, for example a veth pair into a network namespace.
lan_ifaces() {
	{
		nmcli -t -f UUID,DEVICE connection show --active 2>/dev/null | while IFS=: read -r uuid dev; do
			[ -n "$dev" ] || continue
			[ "$(nmcli -g ipv4.method connection show uuid "$uuid" 2>/dev/null)" = shared ] && echo "$dev"
		done
		[ -r "$CONF_DIR/lan-ifaces.override" ] && tr -s ' \t' '\n\n' < "$CONF_DIR/lan-ifaces.override"
	} | grep -E '^[A-Za-z0-9_.-]{1,15}$' | sort -u | while read -r i; do
		[ -d "/sys/class/net/$i" ] && echo "$i"
	done
}

cleanup() {
	while ip rule del priority "$PRIO_LOCAL" 2>/dev/null; do :; done
	while ip rule del priority "$PRIO_VPN" 2>/dev/null; do :; done
	ip route flush table "$TABLE" 2>/dev/null
	nft delete table ip "$NFT_TABLE" 2>/dev/null
	ip route flush cache 2>/dev/null
	rm -f "$STATE_DIR/status"
	return 0
}

other_tun_exists() {
	for f in /sys/class/net/*/tun_flags; do
		[ -e "$f" ] && return 0
	done
	return 1
}

snapshot_modules() {
	mkdir -p "$STATE_DIR"
	[ -e "$STATE_DIR/modules.before" ] || lsmod | awk 'NR>1{print $1}' > "$STATE_DIR/modules.before"
}

unload_modules() {
	[ -r "$STATE_DIR/modules.before" ] || return 0
	for m in $UNLOAD_CANDIDATES; do
		grep -qx "$m" "$STATE_DIR/modules.before" && continue
		[ "$m" = tun ] && other_tun_exists && continue
		modprobe -r "$m" 2>/dev/null
	done
	return 0
}

# Run vpnc-script with a given set of environment changes in a subshell.
run_vpnc() {
	if [ "$OC_ROUTE_SELF" = 1 ]; then
		"$VPNC"
		return $?
	fi
	(
		# LAN only: let vpnc-script configure just the tunnel address. A single
		# host route stands in for the split include list, so it never replaces
		# the default route. No DNS, no excludes and no IPv6 handling.
		unset INTERNAL_IP4_DNS INTERNAL_IP6_DNS INTERNAL_IP6_ADDRESS INTERNAL_IP6_NETMASK
		unset CISCO_SPLIT_EXC CISCO_IPV6_SPLIT_INC CISCO_IPV6_SPLIT_EXC CISCO_SPLIT_DNS
		CISCO_SPLIT_INC=1
		CISCO_SPLIT_INC_0_ADDR=$INTERNAL_IP4_ADDRESS
		CISCO_SPLIT_INC_0_MASK=255.255.255.255
		CISCO_SPLIT_INC_0_MASKLEN=32
		export CISCO_SPLIT_INC CISCO_SPLIT_INC_0_ADDR CISCO_SPLIT_INC_0_MASK CISCO_SPLIT_INC_0_MASKLEN
		exec "$VPNC"
	)
}

valid_ip4() { echo "$1" | grep -Eq '^[0-9]{1,3}(\.[0-9]{1,3}){3}$'; }
valid_net() { echo "$1" | grep -Eq '^[0-9]{1,3}(\.[0-9]{1,3}){3}$'; }

# Fill the policy table with the routes the VPN server pushed (default route when
# it pushed none) and add the rules that steer LAN interfaces to it.
lan_only_routes() {
	has_split=0
	has_default=0
	n=${CISCO_SPLIT_INC:-0}
	i=0
	while [ "$i" -lt "$n" ]; do
		eval "net=\${CISCO_SPLIT_INC_${i}_ADDR}; len=\${CISCO_SPLIT_INC_${i}_MASKLEN}"
		i=$((i + 1))
		valid_net "$net" || continue
		has_split=1
		if [ "$net" = 0.0.0.0 ] && [ "$len" = 0 ]; then
			has_default=1
			continue
		fi
		ip route replace "$net/$len" dev "$TUN" table "$TABLE"
	done
	# No split list pushed means the server wants everything.
	if [ "$has_split" = 0 ] || [ "$has_default" = 1 ]; then
		ip route replace default dev "$TUN" table "$TABLE"
	fi
	n=${CISCO_SPLIT_EXC:-0}
	i=0
	while [ "$i" -lt "$n" ]; do
		eval "net=\${CISCO_SPLIT_EXC_${i}_ADDR}; len=\${CISCO_SPLIT_EXC_${i}_MASKLEN}"
		i=$((i + 1))
		valid_net "$net" || continue
		case "$net" in 0.*|127.*|169.254.*) continue ;; esac
		# Excluded networks fall through to the main table (direct).
		ip route replace throw "$net/$len" table "$TABLE"
	done
	for d in $INTERNAL_IP4_DNS; do
		valid_ip4 "$d" && ip route replace "$d/32" dev "$TUN" table "$TABLE"
	done
}

lan_only_rules() {
	subnets=""
	for i in $LAN; do
		for s in $(ip -4 -o route show dev "$i" proto kernel scope link 2>/dev/null | awk '{print $1}'); do
			subnets="$subnets $s"
		done
	done
	for i in $LAN; do
		for s in $subnets; do
			ip rule add iif "$i" to "$s" lookup main priority "$PRIO_LOCAL"
		done
		ip rule add iif "$i" lookup "$TABLE" priority "$PRIO_VPN"
	done
	ip route flush cache 2>/dev/null
}

write_nft() {
	{
		echo "table ip $NFT_TABLE {"
		if [ "$OC_ROUTE_SELF" != 1 ] && [ -n "$LAN" ] && [ -n "$DNS1" ]; then
			set_list=""
			for i in $LAN; do set_list="$set_list${set_list:+, }\"$i\""; done
			echo "  chain prerouting {"
			echo "    type nat hook prerouting priority dstnat; policy accept;"
			echo "    iifname { $set_list } udp dport 53 dnat to $DNS1"
			echo "    iifname { $set_list } tcp dport 53 dnat to $DNS1"
			echo "  }"
		fi
		echo "  chain forward {"
		echo "    type filter hook forward priority mangle; policy accept;"
		echo "    oifname \"$TUN\" tcp flags syn tcp option maxseg size set rt mtu"
		echo "  }"
		echo "}"
	} | nft -f - 2>&1 || log "nft table not applied (MSS clamp and DNS steering disabled)"
}

do_connect() {
	cleanup
	run_vpnc || return 1
	LAN=""
	DNS1=""
	for d in $INTERNAL_IP4_DNS; do
		valid_ip4 "$d" && { DNS1=$d; break; }
	done
	if [ "$OC_ROUTE_SELF" != 1 ]; then
		LAN=$(lan_ifaces | tr '\n' ' ')
		LAN=${LAN% }
		if [ -z "$LAN" ]; then
			log "no shared LAN interface found; no client traffic will use the VPN"
		else
			lan_only_routes
			lan_only_rules
		fi
		[ -n "$LAN" ] && [ -z "$DNS1" ] && log "server pushed no DNS; LAN clients keep their current resolver"
	fi
	write_nft
	mkdir -p "$STATE_DIR"
	{
		echo "mode=$([ "$OC_ROUTE_SELF" = 1 ] && echo self || echo lan)"
		echo "gateway=$VPNGATEWAY"
		echo "ip=$INTERNAL_IP4_ADDRESS"
		echo "dns=$INTERNAL_IP4_DNS"
		echo "lan=$LAN"
	} > "$STATE_DIR/status"
	return 0
}

do_disconnect() {
	run_vpnc
	rc=$?
	cleanup
	return $rc
}

case "${1:-$reason}" in
	lan-ifaces)
		lan_ifaces
		;;
	preflight)
		if systemctl is-active --quiet openstick-v2raya.service 2>/dev/null; then
			log "v2rayA (openstick-v2raya.service) is active; stop it before using OpenConnect"
			exit 1
		fi
		snapshot_modules
		modprobe tun 2>/dev/null
		cleanup
		;;
	stop)
		cleanup
		unload_modules
		rm -f "$STATE_DIR/modules.before"
		rmdir "$STATE_DIR" 2>/dev/null
		exit 0
		;;
	pre-init)
		"$VPNC"
		;;
	connect)
		do_connect
		;;
	reconnect|attempt-reconnect)
		"$VPNC"
		;;
	disconnect)
		do_disconnect
		;;
	*)
		log "unknown invocation '${1:-$reason}'"
		exit 1
		;;
esac
