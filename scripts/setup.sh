#!/usr/bin/env bash
# Fetch oxabl at the pinned tag and generate the workspace. With DLC set (an
# OpenEdge installation), also write both tools' project files and make the
# `app` database from the workspace's schema; ./bench lsp and ./bench build
# need those, ./bench throughput and ./bench techniques do not.
source "$(dirname "${BASH_SOURCE[0]}")/base.sh"

if [[ ! -d $OXABL_SRC/.git ]]; then
    git clone --quiet --depth 1 --branch "$OXABL_TAG" https://github.com/oxabl-project/oxabl.git "$OXABL_SRC"
fi
# Patches that the pinned tag still needs; each is skipped once the tag has it.
for patch in "$REPO"/patches/*.patch; do
    if git -C "$OXABL_SRC" apply --check "$patch" 2>/dev/null; then
        git -C "$OXABL_SRC" apply "$patch"
        echo "applied $(basename "$patch")"
    fi
done

[[ -e $CORPUS ]] && die "$CORPUS exists; remove it to generate it again"
"$OXABL_SRC/scripts/bench/gen-workspace" --preset erp "$CORPUS" > /dev/null
"$OXABL_SRC/scripts/bench/gen-workspace" --preset erp --stats 2>&1 | grep -E '^(files|roots|lines) +[0-9]+$' | tee "$RESULTS/corpus.txt"
# One hash of every generated file: equal to the one in results/*/corpus.txt
# when this run measures the same input.
(cd "$CORPUS" && find src inc schema oxabl.toml -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum |
    sha256sum | sed 's/ .*//; s/^/sha256 /') | tee -a "$RESULTS/corpus.txt"

if [[ -z ${DLC:-} ]]; then
    echo "DLC is not set: the OpenEdge project files and the database are skipped."
    echo "ready: $CORPUS"
    exit 0
fi
source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

fill() {
    sed -e "s|@OPENEDGE_VERSION@|$OPENEDGE_VERSION|g" -e "s|@WORKERS@|$WORKERS|g" \
        -e "s|@DB@|$DB|g" -e "s|@DBDIR@|$DBDIR|g" -e "s|@DLC@|$DLC|g" \
        -e "s|@OE_LIB@|$OE_LIB|g" -e "s|@WORK@|$WORK|g" "$1"
}
fill "$REPO/templates/openedge-project.json" > "$CORPUS/openedge-project.json"
fill "$REPO/templates/build-overlay.toml" > "$WORK/build-overlay.toml"

if [[ ! -e $DB.db ]]; then
    mkdir -p "$DBDIR"
    fill "$REPO/templates/app.st" > "$DBDIR/app.st"
    printf 'RUN prodict/load_df.p ("%s").\nQUIT.\n' "$CORPUS/schema/app.df" > "$DBDIR/load.p"
    (cd "$DBDIR" && oe_env prostrct create app app.st -blocksize 8192 > /dev/null &&
        oe_env procopy "$DLC/empty8" app > /dev/null &&
        oe_env _progres -b -db "$DB" -1 -p load.p)
    [[ -e $DBDIR/app.e ]] && die "the schema load failed; see $DBDIR/app.e"
fi

"$OXABL_BIN" --version
echo "riverside: $(basename "$RIVERSIDE_EXT")"
(cd "$CORPUS" && "$OXABL_BIN" build --config-overlay "$WORK/build-overlay.toml" --probe | tail -n 1)
echo "ready: $CORPUS"
