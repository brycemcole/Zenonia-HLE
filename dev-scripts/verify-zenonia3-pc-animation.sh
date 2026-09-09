#!/bin/sh

set -eu

if [ "$#" -ne 1 ]; then
    printf 'usage: %s PC_ANIMATION_DIRECTORY\n' "$0" >&2
    exit 2
fi

ASSET_DIR=$1
if [ ! -d "$ASSET_DIR" ]; then
    printf 'missing PC animation directory: %s\n' "$ASSET_DIR" >&2
    exit 1
fi

GREP=${GREP:-/usr/bin/grep}
FIND=${FIND:-/usr/bin/find}
OD=${OD:-/usr/bin/od}
SED=${SED:-/usr/bin/sed}
TR=${TR:-/usr/bin/tr}
WC=${WC:-/usr/bin/wc}

manifest="$ASSET_DIR/.zenonia3-pc-animation.manifest"
if [ ! -f "$manifest" ]; then
    printf 'missing PC animation manifest: %s\n' "$manifest" >&2
    exit 1
fi
if ! $GREP -Fqx 'format=zenonia3-pc-animation-v1' "$manifest"; then
    printf 'unsupported PC animation manifest: %s\n' "$manifest" >&2
    exit 1
fi

expected_pza="$($SED -n 's/^pza_count=//p' "$manifest")"
expected_pzf="$($SED -n 's/^pzf_count=//p' "$manifest")"
expected_pzd="$($SED -n 's/^pzd_count=//p' "$manifest")"
if [ -z "$expected_pza" ] || [ -z "$expected_pzf" ] || [ -z "$expected_pzd" ]; then
    printf 'manifest PC animation counts are incomplete\n' >&2
    exit 1
fi

actual_pza="$($FIND "$ASSET_DIR" -maxdepth 1 -type f -name 'pc_*.pza' | $WC -l | $TR -d '[:space:]')"
actual_pzf="$($FIND "$ASSET_DIR" -maxdepth 1 -type f -name 'pc_*.pzf' | $WC -l | $TR -d '[:space:]')"
actual_pzd="$($FIND "$ASSET_DIR" -maxdepth 1 -type f -name 'pc_*.pzd' | $WC -l | $TR -d '[:space:]')"
if [ "$actual_pza" -ne "$expected_pza" ] || \
    [ "$actual_pzf" -ne "$expected_pzf" ] || \
    [ "$actual_pzd" -ne "$expected_pzd" ]; then
    printf 'PC animation count mismatch: expected pza=%s pzf=%s pzd=%s actual pza=%s pzf=%s pzd=%s\n' \
        "$expected_pza" "$expected_pzf" "$expected_pzd" "$actual_pza" "$actual_pzf" "$actual_pzd" >&2
    exit 1
fi

if ! $GREP -Fqx 'action_table=XlsPCAction.zt1' "$manifest" || \
    [ ! -f "$ASSET_DIR/XlsPCAction.zt1" ]; then
    printf 'missing XlsPCAction.zt1 action table\n' >&2
    exit 1
fi

while IFS= read -r asset; do
    [ -n "$asset" ] || continue
    if [ ! -f "$ASSET_DIR/$asset" ]; then
        printf 'missing PC animation asset: %s\n' "$asset" >&2
        exit 1
    fi
    case "$asset" in
        *.pza) expected_magic=505a4101 ;;
        *.pzf) expected_magic=505a4601 ;;
        *.pzd) expected_magic=505a4402 ;;
        *) continue ;;
    esac
    actual_magic="$($OD -An -tx1 -N4 "$ASSET_DIR/$asset" | $TR -d '[:space:]')"
    if [ "$actual_magic" != "$expected_magic" ]; then
        printf 'invalid %s magic: %s\n' "$asset" "$actual_magic" >&2
        exit 1
    fi
done <<EOF
$($SED -n 's/^asset=//p' "$manifest")
EOF

printf 'verified PC animation assets: pza=%s pzf=%s pzd=%s output=%s\n' \
    "$actual_pza" "$actual_pzf" "$actual_pzd" "$ASSET_DIR"
