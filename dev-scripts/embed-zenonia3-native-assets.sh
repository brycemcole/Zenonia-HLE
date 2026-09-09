#!/bin/sh

set -eu

PACKAGE="${Z3_PACKAGE:-${SRCROOT:-.}/ios-launcher/Zenonia3.z3pkg}"
OUTPUT="${Z3_NATIVE_ASSET_DIR:-}"
DRY_RUN=0

while [ "$#" -gt 0 ]; do
    case "$1" in
        --package)
            PACKAGE=$2
            shift 2
            ;;
        --output)
            OUTPUT=$2
            shift 2
            ;;
        --dry-run)
            DRY_RUN=1
            shift
            ;;
        *)
            printf 'unknown option: %s\n' "$1" >&2
            exit 2
            ;;
    esac
done

if [ ! -f "$PACKAGE" ]; then
    printf 'missing package: %s\n' "$PACKAGE" >&2
    exit 1
fi

if [ -z "$OUTPUT" ] && [ "$DRY_RUN" -eq 0 ]; then
    printf '%s\n' '--output is required unless --dry-run is used' >&2
    exit 2
fi

UNZIP=${UNZIP:-/usr/bin/unzip}
GREP=${GREP:-/usr/bin/grep}
SORT=${SORT:-/usr/bin/sort}
WC=${WC:-/usr/bin/wc}
MKDIR=${MKDIR:-/bin/mkdir}
MKTemp=${MKTemp:-/usr/bin/mktemp}
RM=${RM:-/bin/rm}
MV=${MV:-/bin/mv}
CP=${CP:-/bin/cp}
FIND=${FIND:-/usr/bin/find}
SIPS=${SIPS:-/usr/bin/sips}

TMP_DIR="$($MKTemp -d "${TMPDIR:-/tmp}/zenonia3-native.XXXXXX")"
trap '$RM -rf "$TMP_DIR"' EXIT HUP INT TERM

LIST="$TMP_DIR/list"
MAP_ZT1="$TMP_DIR/map-zt1"
MAP_PZX="$TMP_DIR/map-pzx"
$UNZIP -Z1 "$PACKAGE" > "$LIST"

required_paths='data/StrCODE.zt1
data/XlsMap.zt1
data/XlsQUEST.zt1
data/XlsTitle.zt1
data/XlsItem.zt1
data/XlsDropItem.zt1
data/XlsPCNew.zt1
data/XlsPCStatUp.zt1
data/XlsPCAction.zt1
XlsBalance.zt1
data/XlsNPC.zt1
data/XlsChar.zt1
data/XlsGameData.zt1
data/StrQuestSum.zt1
data/StrQuestDetail.zt1
data/StrQuestComplete.zt1
dynamic/BGIce.pzx
com/Fairy.pzx
com/Fairy.mpl
dynamic/ItemIconComm.pzx
dynamic/ItemIconComm.mpl
ptc/001.ptc
ptc/ptcimg.pzx
data/XlsParticle.zt1
pc/000.pza
pc/001.pza
pc/002.pza
pc/003.pza
pc/head/0/000.pzd
pc/armor/0/000.pzd
pc/side_hand/0/000.pzd
pc/weapon/0/000.pzd
pc/effect/0/000.pzd
pc/head/1/000.pzd
pc/head/2/000.pzd
pc/head/3/000.pzd
pc/armor/1/000.pzd
pc/armor/2/000.pzd
pc/armor/3/000.pzd
pc/side_hand/1/000.pzd
pc/side_hand/2/000.pzd
pc/weapon/1/000.pzd
pc/weapon/2/000.pzd
pc/weapon/3/000.pzd
pc/effect/1/000.pzd
pc/effect/2/000.pzd
pc/effect/3/000.pzd
korean/data/StrPopup.zt1
ui_logo_gamevil.png
ui_menu_back0.png
ui_menu_back1.png
ui_title_logo5.png
ui_menu_continue.png
ui_menu_continue_click.png
ui_menu_newgame.png
ui_menu_newgame_click.png
ui_menu_options.png
ui_menu_options_click.png
ui_menu_community.png
ui_menu_community_click.png
ui_menu_help.png
ui_menu_help_click.png
ui_menu_about.png
ui_menu_about_click.png
ui_title_bg.png
ui_dpad.png
ui_attack.png
ui_menu.png
ui_save.png
ui_save_click.png
ui_quickslot_bg.png
ui_change.png
ui_change_click.png
ui_custom_skill.png
ui_custom_skill_bg.png
ui_dpad_up.png
ui_dpad_down.png
ui_dpad_left.png
ui_dpad_right.png
ui_attack_click.png
ui_menu_click.png
ui_title_touchthescreen.png
close_button.png
grade.png'

while IFS= read -r path; do
    [ -n "$path" ] || continue
    archive_path="Payload/zenonia3.app/$path"
    if ! $GREP -Fqx "$archive_path" "$LIST"; then
        printf 'missing package entry: %s\n' "$archive_path" >&2
        exit 1
    fi
done <<EOF
$required_paths
EOF

$GREP -E '^Payload/zenonia3\.app/map/[0-9][0-9][0-9]\.zt1$' "$LIST" | $SORT > "$MAP_ZT1" || :
$GREP -E '^Payload/zenonia3\.app/map/([0-9][0-9][0-9]|worldmap)\.pzx$' "$LIST" | $SORT > "$MAP_PZX" || :

map_zt1_count="$($WC -l < "$MAP_ZT1" | tr -d ' ')"
map_pzx_count="$($WC -l < "$MAP_PZX" | tr -d ' ')"

if [ "$map_zt1_count" -eq 0 ] || [ "$map_pzx_count" -eq 0 ]; then
    printf 'map extraction set is incomplete: zt1=%s pzx=%s\n' "$map_zt1_count" "$map_pzx_count" >&2
    exit 1
fi

if [ "$DRY_RUN" -eq 1 ]; then
    printf 'package=%s\n' "$PACKAGE"
    printf 'map_zt1_count=%s\n' "$map_zt1_count"
    printf 'map_pzx_count=%s\n' "$map_pzx_count"
    printf '%s\n' 'pc_animation=pc_000.pza'
    printf '%s\n' 'dependency=map_014.zt1:map_003.pzx'
    printf '%s\n' 'dependency=map_015.zt1:map_003.pzx'
    printf '%s\n' 'dependency=map_150.zt1:map_100.pzx'
    printf '%s\n' 'dependency=map_156.zt1:map_100.pzx'
    printf '%s\n' 'background=map_014.zt1:map_206.zt1'
    printf '%s\n' 'background=map_015.zt1:map_205.zt1'
    exit 0
fi

$MKDIR -p "$OUTPUT"
$FIND "$OUTPUT" -type f \( -name 'map_*.zt1' -o -name 'map_*.pzx' \) -delete

extract_entry() {
    source_path=$1
    destination=$2
    temporary="$destination.tmp.$$"
    $UNZIP -p "$PACKAGE" "$source_path" > "$temporary"
    $MV "$temporary" "$destination"
}

extract_png() {
    source_path=$1
    destination=$2
    temporary="$TMP_DIR/$(basename "$destination").raw"
    $UNZIP -p "$PACKAGE" "$source_path" > "$temporary"
    if [ -x "$SIPS" ]; then
        $SIPS -s format png "$temporary" --out "$destination" >/dev/null
    else
        $CP "$temporary" "$destination"
    fi
    $RM -f "$temporary"
}

for path in $required_paths; do
    case "$path" in
        data/StrCODE.zt1) destination="$OUTPUT/StrCODE.zt1" ;;
        dynamic/BGIce.pzx) destination="$OUTPUT/dynamic_BGIce.pzx" ;;
        com/Fairy.pzx) destination="$OUTPUT/com_Fairy.pzx" ;;
        com/Fairy.mpl) destination="$OUTPUT/com_Fairy.mpl" ;;
        dynamic/ItemIconComm.pzx) destination="$OUTPUT/dynamic_ItemIconComm.pzx" ;;
        dynamic/ItemIconComm.mpl) destination="$OUTPUT/dynamic_ItemIconComm.mpl" ;;
        ptc/001.ptc) destination="$OUTPUT/ptc_001.ptc" ;;
        ptc/ptcimg.pzx) destination="$OUTPUT/ptc_ptcimg.pzx" ;;
        data/XlsParticle.zt1) destination="$OUTPUT/XlsParticle.zt1" ;;
        data/XlsPCAction.zt1|XlsBalance.zt1) destination="$OUTPUT/${path##*/}" ;;
        data/XlsMap.zt1) destination="$OUTPUT/XlsMap.zt1" ;;
        data/XlsTitle.zt1) destination="$OUTPUT/XlsTitle.zt1" ;;
        data/XlsItem.zt1|data/XlsDropItem.zt1|data/XlsPCNew.zt1|data/XlsPCStatUp.zt1|data/XlsQUEST.zt1|data/XlsNPC.zt1|data/XlsChar.zt1|data/XlsGameData.zt1|data/StrQuestSum.zt1|data/StrQuestDetail.zt1|data/StrQuestComplete.zt1) destination="$OUTPUT/${path##*/}" ;;
        pc/000.pza) destination="$OUTPUT/pc_000.pza" ;;
        pc/001.pza|pc/002.pza|pc/003.pza) destination="$OUTPUT/pc_${path##*/}" ;;
        pc/head/0/000.pzd) destination="$OUTPUT/pc_head_0_000.pzd" ;;
        pc/armor/0/000.pzd) destination="$OUTPUT/pc_armor_0_000.pzd" ;;
        pc/side_hand/0/000.pzd) destination="$OUTPUT/pc_side_hand_0_000.pzd" ;;
        pc/weapon/0/000.pzd) destination="$OUTPUT/pc_weapon_0_000.pzd" ;;
        pc/effect/0/000.pzd) destination="$OUTPUT/pc_effect_0_000.pzd" ;;
        pc/head/1/000.pzd) destination="$OUTPUT/pc_head_1_000.pzd" ;;
        pc/head/2/000.pzd) destination="$OUTPUT/pc_head_2_000.pzd" ;;
        pc/head/3/000.pzd) destination="$OUTPUT/pc_head_3_000.pzd" ;;
        pc/armor/1/000.pzd) destination="$OUTPUT/pc_armor_1_000.pzd" ;;
        pc/armor/2/000.pzd) destination="$OUTPUT/pc_armor_2_000.pzd" ;;
        pc/armor/3/000.pzd) destination="$OUTPUT/pc_armor_3_000.pzd" ;;
        pc/side_hand/1/000.pzd) destination="$OUTPUT/pc_side_hand_1_000.pzd" ;;
        pc/side_hand/2/000.pzd) destination="$OUTPUT/pc_side_hand_2_000.pzd" ;;
        pc/weapon/1/000.pzd) destination="$OUTPUT/pc_weapon_1_000.pzd" ;;
        pc/weapon/2/000.pzd) destination="$OUTPUT/pc_weapon_2_000.pzd" ;;
        pc/weapon/3/000.pzd) destination="$OUTPUT/pc_weapon_3_000.pzd" ;;
        pc/effect/1/000.pzd) destination="$OUTPUT/pc_effect_1_000.pzd" ;;
        pc/effect/2/000.pzd) destination="$OUTPUT/pc_effect_2_000.pzd" ;;
        pc/effect/3/000.pzd) destination="$OUTPUT/pc_effect_3_000.pzd" ;;
        korean/data/StrPopup.zt1) destination="$OUTPUT/StrPopup.zt1" ;;
        *) destination="$OUTPUT/$path" ;;
    esac
    case "$path" in
        *.png)
            extract_png "Payload/zenonia3.app/$path" "$destination"
            ;;
        *)
            extract_entry "Payload/zenonia3.app/$path" "$destination"
            ;;
    esac
done

$GREP -E '^Payload/zenonia3\.app/[0-9][0-9][0-9]\.(mp3|caf)$' "$LIST" | while IFS= read -r archive_path; do
    extract_entry "$archive_path" "$OUTPUT/${archive_path##*/}"
done

while IFS= read -r archive_path; do
    [ -n "$archive_path" ] || continue
    filename=${archive_path##*/}
    stem=${filename%.*}
    extension=${filename##*.}
    extract_entry "$archive_path" "$OUTPUT/map_${stem}.${extension}"
done < "$MAP_ZT1"

while IFS= read -r archive_path; do
    [ -n "$archive_path" ] || continue
    filename=${archive_path##*/}
    stem=${filename%.*}
    extension=${filename##*.}
    case "$stem" in
        worldmap)
            destination="$OUTPUT/${stem}.${extension}"
            ;;
        *)
            destination="$OUTPUT/map_${stem}.${extension}"
            ;;
    esac
    extract_entry "$archive_path" "$destination"
done < "$MAP_PZX"

manifest="$OUTPUT/.zenonia3-native-assets.manifest"
manifest_tmp="$manifest.tmp.$$"
{
    printf '%s\n' 'format=zenonia3-native-assets-v2'
    printf 'map_zt1_count=%s\n' "$map_zt1_count"
    printf 'map_pzx_count=%s\n' "$map_pzx_count"
    printf '%s\n' 'pc_animation=pc_000.pza'
    printf '%s\n' 'dependency=map_014.zt1:map_003.pzx'
    printf '%s\n' 'dependency=map_015.zt1:map_003.pzx'
    printf '%s\n' 'dependency=map_150.zt1:map_100.pzx'
    printf '%s\n' 'dependency=map_156.zt1:map_100.pzx'
    printf '%s\n' 'background=map_014.zt1:map_206.zt1'
    printf '%s\n' 'background=map_015.zt1:map_205.zt1'
} > "$manifest_tmp"
$MV "$manifest_tmp" "$manifest"

printf 'embedded native assets: map_zt1=%s map_pzx=%s output=%s\n' "$map_zt1_count" "$map_pzx_count" "$OUTPUT"
