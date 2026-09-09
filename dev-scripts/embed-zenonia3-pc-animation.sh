#!/bin/sh

set -eu

PACKAGE="${Z3_PACKAGE:-${SRCROOT:-.}/ios-launcher/Zenonia3.z3pkg}"
OUTPUT="${Z3_PC_ANIMATION_DIR:-}"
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
TR=${TR:-/usr/bin/tr}
MKDIR=${MKDIR:-/bin/mkdir}
MKTemp=${MKTemp:-/usr/bin/mktemp}
RM=${RM:-/bin/rm}
MV=${MV:-/bin/mv}
FIND=${FIND:-/usr/bin/find}

TMP_DIR="$($MKTemp -d "${TMPDIR:-/tmp}/zenonia3-pc-animation.XXXXXX")"
trap '$RM -rf "$TMP_DIR"' EXIT HUP INT TERM

LIST="$TMP_DIR/list"
PZA_LIST="$TMP_DIR/pza"
PZF_LIST="$TMP_DIR/pzf"
PZD_LIST="$TMP_DIR/pzd"
$UNZIP -Z1 "$PACKAGE" > "$LIST"

$GREP -E '^Payload/zenonia3\.app/pc/[0-9][0-9][0-9]\.pza$' "$LIST" | $SORT > "$PZA_LIST" || :
$GREP -E '^Payload/zenonia3\.app/pc/.+\.pzf$' "$LIST" | $SORT > "$PZF_LIST" || :
$GREP -E '^Payload/zenonia3\.app/pc/.+\.pzd$' "$LIST" | $SORT > "$PZD_LIST" || :

pza_count="$($WC -l < "$PZA_LIST" | $TR -d '[:space:]')"
pzf_count="$($WC -l < "$PZF_LIST" | $TR -d '[:space:]')"
pzd_count="$($WC -l < "$PZD_LIST" | $TR -d '[:space:]')"
action_path='Payload/zenonia3.app/data/XlsPCAction.zt1'

if [ "$pza_count" -ne 4 ] || [ "$pzf_count" -ne 19 ] || [ "$pzd_count" -ne 108 ]; then
    printf 'PC animation set is incomplete: pza=%s pzf=%s pzd=%s\n' \
        "$pza_count" "$pzf_count" "$pzd_count" >&2
    exit 1
fi
if ! $GREP -Fqx "$action_path" "$LIST"; then
    printf 'missing package entry: %s\n' "$action_path" >&2
    exit 1
fi

flat_name() {
    archive_path=$1
    relative=${archive_path#Payload/zenonia3.app/pc/}
    filename=${relative##*/}
    extension=${filename##*.}
    case "$extension" in
        pza)
            printf 'pc_%s\n' "$filename"
            ;;
        pzf)
            category=${relative%%/*}
            printf 'pc_%s_0_%s\n' "$category" "$filename"
            ;;
        pzd)
            category=${relative%%/*}
            rest=${relative#*/}
            class_id=${rest%%/*}
            frame=${rest##*/}
            printf 'pc_%s_%s_%s\n' "$category" "$class_id" "$frame"
            ;;
        *)
            printf '%s\n' "$filename"
            ;;
    esac
}

if [ "$DRY_RUN" -eq 1 ]; then
    printf 'package=%s\n' "$PACKAGE"
    printf 'pza_count=%s\n' "$pza_count"
    printf 'pzf_count=%s\n' "$pzf_count"
    printf 'pzd_count=%s\n' "$pzd_count"
    printf '%s\n' 'action_table=XlsPCAction.zt1'
    while IFS= read -r archive_path; do
        [ -n "$archive_path" ] || continue
        printf 'asset=%s\n' "$(flat_name "$archive_path")"
    done < "$PZA_LIST"
    while IFS= read -r archive_path; do
        [ -n "$archive_path" ] || continue
        printf 'asset=%s\n' "$(flat_name "$archive_path")"
    done < "$PZF_LIST"
    while IFS= read -r archive_path; do
        [ -n "$archive_path" ] || continue
        printf 'asset=%s\n' "$(flat_name "$archive_path")"
    done < "$PZD_LIST"
    exit 0
fi

$MKDIR -p "$OUTPUT"
$FIND "$OUTPUT" -maxdepth 1 -type f \( \
    -name 'pc_*.pza' -o \
    -name 'pc_*.pzf' -o \
    -name 'pc_*.pzd' -o \
    -name 'XlsPCAction.zt1' -o \
    -name '.zenonia3-pc-animation.manifest' \
\) -delete

extract_entry() {
    source_path=$1
    destination=$2
    temporary="$TMP_DIR/$(basename "$destination").tmp"
    $UNZIP -p "$PACKAGE" "$source_path" > "$temporary"
    $MV "$temporary" "$destination"
}

extract_list() {
    list=$1
    while IFS= read -r archive_path; do
        [ -n "$archive_path" ] || continue
        extract_entry "$archive_path" "$OUTPUT/$(flat_name "$archive_path")"
    done < "$list"
}

extract_list "$PZA_LIST"
extract_list "$PZF_LIST"
extract_list "$PZD_LIST"
extract_entry "$action_path" "$OUTPUT/XlsPCAction.zt1"

manifest="$OUTPUT/.zenonia3-pc-animation.manifest"
manifest_tmp="$manifest.tmp.$$"
{
    printf '%s\n' 'format=zenonia3-pc-animation-v1'
    printf 'pza_count=%s\n' "$pza_count"
    printf 'pzf_count=%s\n' "$pzf_count"
    printf 'pzd_count=%s\n' "$pzd_count"
    printf '%s\n' 'action_table=XlsPCAction.zt1'
    while IFS= read -r archive_path; do
        [ -n "$archive_path" ] || continue
        printf 'asset=%s\n' "$(flat_name "$archive_path")"
    done < "$PZA_LIST"
    while IFS= read -r archive_path; do
        [ -n "$archive_path" ] || continue
        printf 'asset=%s\n' "$(flat_name "$archive_path")"
    done < "$PZF_LIST"
    while IFS= read -r archive_path; do
        [ -n "$archive_path" ] || continue
        printf 'asset=%s\n' "$(flat_name "$archive_path")"
    done < "$PZD_LIST"
} > "$manifest_tmp"
$MV "$manifest_tmp" "$manifest"

printf 'embedded PC animation assets: pza=%s pzf=%s pzd=%s output=%s\n' \
    "$pza_count" "$pzf_count" "$pzd_count" "$OUTPUT"
