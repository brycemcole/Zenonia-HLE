#!/bin/sh

set -eu

if [ "$#" -ne 1 ]; then
    printf 'usage: %s Zenonia3Native.app\n' "$0" >&2
    exit 2
fi

APP=$1
if [ ! -d "$APP" ]; then
    printf 'missing app bundle: %s\n' "$APP" >&2
    exit 1
fi

if [ -d "$APP/native-assets" ]; then
    ASSET_DIR="$APP/native-assets"
elif [ -f "$APP/.zenonia3-native-assets.manifest" ]; then
    ASSET_DIR=$APP
else
    printf 'missing native asset directory below: %s\n' "$APP" >&2
    exit 1
fi

GREP=${GREP:-/usr/bin/grep}
FIND=${FIND:-/usr/bin/find}
WC=${WC:-/usr/bin/wc}
SED=${SED:-/usr/bin/sed}

manifest="$ASSET_DIR/.zenonia3-native-assets.manifest"
if [ ! -f "$manifest" ]; then
    printf 'missing asset manifest: %s\n' "$manifest" >&2
    exit 1
fi

required_assets='StrCODE.zt1
XlsMap.zt1
XlsPCNew.zt1
XlsPCStatUp.zt1
dynamic_BGIce.pzx
ptc_001.ptc
ptc_ptcimg.pzx
XlsParticle.zt1
ui_logo_gamevil.png
ui_menu_back0.png
ui_menu_back1.png
ui_title_logo5.png
ui_menu_continue.png
ui_menu_newgame.png
ui_title_bg.png
ui_dpad.png
ui_attack.png
ui_menu.png
pc_000.pza
pc_001.pza
pc_002.pza
pc_003.pza
XlsPCAction.zt1
XlsBalance.zt1
pc_head_0_000.pzd
pc_armor_0_000.pzd
pc_side_hand_0_000.pzd
pc_weapon_0_000.pzd
pc_effect_0_000.pzd
script_map_010_002.zt1
script_output_dlg.dlg
intro_script.zt1
logo.pzx
TeamLogo.pzx
Title.pzx
opening.pzx
certi.pzx
ZeroGrade.pzx'

while IFS= read -r asset; do
    [ -n "$asset" ] || continue
    if [ ! -f "$ASSET_DIR/$asset" ]; then
        printf 'missing bundled asset: %s\n' "$asset" >&2
        exit 1
    fi
done <<EOF
$required_assets
EOF

expected_zt1="$($SED -n 's/^map_zt1_count=//p' "$manifest")"
expected_pzx="$($SED -n 's/^map_pzx_count=//p' "$manifest")"
actual_zt1="$($FIND "$ASSET_DIR" -maxdepth 1 -type f -name 'map_*.zt1' | $WC -l | tr -d ' ')"
actual_numeric_pzx="$($FIND "$ASSET_DIR" -maxdepth 1 -type f -name 'map_*.pzx' | $WC -l | tr -d ' ')"
actual_worldmap="$($FIND "$ASSET_DIR" -maxdepth 1 -type f -name 'worldmap.pzx' | $WC -l | tr -d ' ')"
actual_pzx=$((actual_numeric_pzx + actual_worldmap))

if [ -z "$expected_zt1" ] || [ -z "$expected_pzx" ]; then
    printf 'manifest map counts are incomplete\n' >&2
    exit 1
fi
if [ "$actual_zt1" -ne "$expected_zt1" ] || [ "$actual_pzx" -ne "$expected_pzx" ]; then
    printf 'map coverage mismatch: expected zt1=%s pzx=%s actual zt1=%s pzx=%s\n' \
        "$expected_zt1" "$expected_pzx" "$actual_zt1" "$actual_pzx" >&2
    exit 1
fi

for dependency in \
    'map_014.zt1:map_003.pzx' \
    'map_015.zt1:map_003.pzx' \
    'map_150.zt1:map_100.pzx' \
    'map_156.zt1:map_100.pzx'; do
    layout=${dependency%%:*}
    tileset=${dependency##*:}
    if [ ! -f "$ASSET_DIR/$layout" ] || [ ! -f "$ASSET_DIR/$tileset" ]; then
        printf 'missing room dependency: %s\n' "$dependency" >&2
        exit 1
    fi
    if ! $GREP -Fqx "dependency=$dependency" "$manifest"; then
        printf 'missing manifest dependency: %s\n' "$dependency" >&2
        exit 1
    fi
done

for dependency in \
    'map_014.zt1:map_206.zt1' \
    'map_015.zt1:map_205.zt1'; do
    layout=${dependency%%:*}
    background=${dependency##*:}
    if [ ! -f "$ASSET_DIR/$layout" ] || [ ! -f "$ASSET_DIR/$background" ]; then
        printf 'missing background dependency: %s\n' "$dependency" >&2
        exit 1
    fi
    if ! $GREP -Fqx "background=$dependency" "$manifest"; then
        printf 'missing manifest background dependency: %s\n' "$dependency" >&2
        exit 1
    fi
done

printf 'verified %s: map_zt1=%s map_pzx=%s numeric_pzx=%s worldmap_pzx=%s\n' \
    "$APP" "$actual_zt1" "$actual_pzx" "$actual_numeric_pzx" "$actual_worldmap"
