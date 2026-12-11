# shellcheck shell=bash
# Settings of the scripts that need OpenEdge and the two VS Code extensions.
# Source it; do not run it. `base.sh` holds what every script needs.
source "$(dirname "${BASH_SOURCE[0]}")/base.sh"

# OpenEdge: DLC is required; OE_LIB is an optional directory of shared libraries
# that the OpenEdge binaries need and the system lacks (for example libcrypt.so.1).
: "${DLC:?set DLC to an OpenEdge $OPENEDGE_VERSION installation with a developer licence}"
[[ -x $DLC/bin/_progres ]] || die "$DLC/bin/_progres not found"
OE_LIB=${OE_LIB:-}
oe_env() {
    env DLC="$DLC" PROTERMCAP="$DLC/protermcap" TERM=xterm \
        LD_LIBRARY_PATH="${OE_LIB}${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" PATH="$DLC/bin:$PATH" "$@"
}

# The two VS Code extensions, as `code --install-extension <id>@<version>` installs them.
EXT_DIR=${VSCODE_EXTENSIONS:-$HOME/.vscode/extensions}
find_ext() {
    local hit
    hit=$(compgen -G "$EXT_DIR/$1-$2*" | head -n 1 || true)
    [[ -n $hit ]] || die "extension $1@$2 not found in $EXT_DIR; run: code --install-extension $1@$2"
    echo "$hit"
}
OXABL_BIN=${OXABL_BIN:-$(find_ext oxabl-project.oxabl "$OXABL_EXT_VERSION")/server/oxabl}
RIVERSIDE_EXT=${RIVERSIDE_EXT:-$(find_ext riversidesoftware.openedge-abl-lsp "$RIVERSIDE_EXT_VERSION")}
[[ -x $OXABL_BIN ]] || die "$OXABL_BIN is not executable"

# Remove what one tool's build left in the corpus, so the next run starts cold.
# Only these fixed paths below the corpus are deleted.
clean_corpus() {
    local p
    for p in rs-build .builder build .oxabl; do
        rm -rf -- "${CORPUS:?}/$p"
    done
}
