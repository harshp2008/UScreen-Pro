#!/bin/bash
# Make the tablet vanish for SECONDS, then bring it back (record 128). Run as root.
# Disabling the USB port looks to adb and the daemon like a pulled cable. (Unbinding or de-authorising the device
# doesn't hold: adb claims it again through usbfs, or the tablet re-enumerates as a new device.) Dropping packets to
# the tablet's Wi-Fi address keeps the daemon from handing over to Wi-Fi. The trap undoes both, however it ends.
#   unplug.sh PORT_DIR TABLET_IP SECONDS    (PORT_DIR e.g. /sys/bus/usb/devices/3-0:1.0/usb3-port6; "-" skips
#                                            either part)
PORT=$1
IP=$2
SECS=$3
[ -n "$SECS" ] || { echo "usage: unplug.sh PORT_DIR|- TABLET_IP|- SECONDS" >&2; exit 2; }

restore() {
    [ "$IP" != - ] && iptables -D OUTPUT -d "$IP" -j DROP 2>/dev/null
    [ "$PORT" != - ] && echo 0 > "$PORT/disable" 2>/dev/null
}
trap restore EXIT

[ "$IP" != - ] && iptables -I OUTPUT -d "$IP" -j DROP
[ "$PORT" != - ] && echo 1 > "$PORT/disable"
sleep "$SECS"
