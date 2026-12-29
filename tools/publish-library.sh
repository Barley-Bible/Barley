#!/usr/bin/env bash
# Publish Barley's resource library: pack .sheaf files, update the signed
# catalogue, and (with --push) replace the gh-pages branch of the library
# repository, which GitHub Pages serves at https://<owner>.github.io/<name>/.
#
#   tools/publish-library.sh --keys DIR [options] [FILE.sheaf ...]
#
#   --keys DIR           publisher.key/.cert, repository.key/.cert and root.pub
#                        (secret keys: keep DIR off any repository)
#   --repo OWNER/NAME    library repository (default Barley-Bible/library)
#   --current DIR        start from this folder instead of the published branch
#   --fresh              start over instead of updating: every file must be
#                        given, and the new catalogue is signed by these keys
#                        (needed once, when the repository key changes)
#   --name NAME          catalogue name (first publish: required)
#   --remove ID          drop a resource (repeatable)
#   --trust-update FILE  publish a signed trust.sheaftrust
#   --push               force-push the result to the gh-pages branch
#
# Each publish gets a sequence from the UTC time (YYYYMMDDhhmmss), so
# catalogues and re-packed resources always move forward. Only the .sheaf
# files given are re-packed; everything else is carried over unchanged.
# The result is checked as a device that trusts only root.pub would check
# it, before anything is pushed. Signing happens here, on this machine;
# GitHub only ever sees signed files.
#
# Every resource the library publishes has an id under org.barleybible (D47).
# The importers name their sources, so each file is first copied with its id
# from tools/library-ids.tsv (and its alignment targets renamed with it,
# `sheaf set-id`); a file whose id is in neither column is refused, and so is
# a catalogue that would still list an id outside org.barleybible.
set -euo pipefail

here=$(cd "$(dirname "$0")/.." && pwd)
SHEAF=${SHEAF:-$here/sheaf/target/release/sheaf}
repo=Barley-Bible/library
keys= current= name= trust_update= push=0 fresh=0
remove=() files=()
while [ $# -gt 0 ]; do
    case $1 in
        --keys) keys=$2; shift 2 ;;
        --repo) repo=$2; shift 2 ;;
        --current) current=$2; shift 2 ;;
        --name) name=$2; shift 2 ;;
        --remove) remove+=("$2"); shift 2 ;;
        --trust-update) trust_update=$2; shift 2 ;;
        --push) push=1; shift ;;
        --fresh) fresh=1; shift ;;
        -h|--help) sed -n '2,25p' "$0"; exit 0 ;;
        -*) echo "unknown option $1" >&2; exit 2 ;;
        *) files+=("$1"); shift ;;
    esac
done
[ -n "$keys" ] || { echo "--keys DIR is required" >&2; exit 2; }
for f in publisher.key publisher.cert repository.key repository.cert root.pub; do
    [ -f "$keys/$f" ] || { echo "missing $keys/$f" >&2; exit 2; }
done
[ -x "$SHEAF" ] || { echo "no sheaf binary at $SHEAF (cargo build --release in sheaf/, or set SHEAF)" >&2; exit 2; }

work=$(mktemp -d "${TMPDIR:-/tmp}/barley-publish.XXXXXX")
seq=$(date -u +%Y%m%d%H%M%S)
echo "working in $work, sequence $seq"

gitgh() { git -c credential.helper= -c credential.helper='!gh auth git-credential' "$@"; }
if [ -z "$current" ]; then
    # the published branch is the current state; a first publish has none
    heads=$(GIT_TERMINAL_PROMPT=0 gitgh ls-remote --heads "https://github.com/$repo.git" gh-pages) \
        || { echo "cannot read https://github.com/$repo.git (does it exist, and can gh reach it?)" >&2; exit 1; }
    if [ -n "$heads" ]; then
        GIT_TERMINAL_PROMPT=0 gitgh clone -q --depth 1 --branch gh-pages "https://github.com/$repo.git" "$work/current"
        current=$work/current
    fi
fi

# the library's ids (D47): importer's id -> library id
declare -A library_id=()
targets=()
while IFS=$'\t' read -r old new rest; do
    case $old in ''|'#'*) continue ;; esac
    [ -n "$new" ] && [ -z "$rest" ] || { echo "tools/library-ids.tsv: bad line: $old" >&2; exit 2; }
    case $new in org.barleybible.?*) ;; *) echo "tools/library-ids.tsv: $new is not under org.barleybible" >&2; exit 2 ;; esac
    library_id[$old]=$new
    targets+=(--target "$old=$new")
done < "$here/tools/library-ids.tsv"

mkdir -p "$work/packs" "$work/renamed"
packs=()
for f in "${files[@]}"; do
    id=$("$SHEAF" info "$f" | awk '$1 == "resource.id" { print $2; exit }')
    [ -n "$id" ] || { echo "$f: no resource.id" >&2; exit 1; }
    if [ -n "${library_id[$id]:-}" ]; then
        r=$work/renamed/$(basename "$f")
        [ -e "$r" ] && { echo "two files named $(basename "$f")" >&2; exit 2; }
        "$SHEAF" set-id "$f" -o "$r" --id "${library_id[$id]}" "${targets[@]}"
        f=$r
    else
        case $id in
            org.barleybible.?*) ;;
            *) echo "$f: $id is not a library id: add it to tools/library-ids.tsv (D47)" >&2; exit 2 ;;
        esac
    fi
    p=$work/packs/$(basename "${f%.sheaf}").sheafpack
    "$SHEAF" pack "$f" -o "$p" --key "$keys/publisher.key" --cert "$keys/publisher.cert" --sequence "$seq"
    packs+=("$p")
done

site=$work/site
if [ "$fresh" = 1 ] && [ ${#remove[@]} -gt 0 ]; then
    echo "--remove makes no sense with --fresh: only the files given are published" >&2; exit 2
fi
if [ "$fresh" = 0 ] && [ -n "$current" ] && [ -f "$current/index.sheafindex" ]; then
    args=(repo update "$current" -o "$site" --key "$keys/repository.key" --cert "$keys/repository.cert" --sequence "$seq")
    for p in "${packs[@]}"; do args+=(--add "$p"); done
    for r in "${remove[@]}"; do args+=(--remove "$r"); done
    [ -n "$name" ] && args+=(--name "$name")
    [ -n "$trust_update" ] && args+=(--trust-update "$trust_update")
    "$SHEAF" "${args[@]}"
else
    [ -n "$name" ] || { echo "first publish: --name is required" >&2; exit 2; }
    [ ${#packs[@]} -gt 0 ] || { echo "first publish: give at least one .sheaf file" >&2; exit 2; }
    "$SHEAF" repo build "${packs[@]}" -o "$site" --name "$name" --key "$keys/repository.key" --cert "$keys/repository.cert" --sequence "$seq"
    [ -n "$trust_update" ] && cp "$trust_update" "$site/trust.sheaftrust"
fi

# check it as a device that trusts only the root
"$SHEAF" repo verify "$site" --trust "$keys/root.pub"
outside=$("$SHEAF" repo list "$site" --trust "$keys/root.pub" | awk 'NR > 1 && $1 !~ /^org\.barleybible\./ { print $1 }')
[ -z "$outside" ] || { echo "the catalogue would list ids outside org.barleybible (D47): $outside" >&2; exit 1; }

# for people who open the address in a browser: what it holds, each with a
# download link (tools/library-page.py), and the root key to check packs with
url="https://$(echo "${repo%%/*}" | tr '[:upper:]' '[:lower:]').github.io/${repo#*/}/"
cp "$keys/root.pub" "$site/root.pub"
fingerprint=$("$SHEAF" fingerprint "$keys/root.pub" | grep -oE '([0-9a-f]{4} ){7}[0-9a-f]{4}' | head -1)
[ -n "$fingerprint" ] || { echo "couldn't read the root key's fingerprint" >&2; exit 1; }
python3 -I "$here/tools/library-page.py" "$site" "$url" "$fingerprint"
touch "$site/.nojekyll"
echo "site ready: $site"

if [ "$push" = 1 ]; then
    cd "$site"
    git init -q
    git checkout -q --orphan gh-pages
    git add -A
    git -c user.name="Barley Dev" -c user.email="362892963+barleybible@users.noreply.github.com" commit -q -m "Library catalogue $seq"
    GIT_TERMINAL_PROMPT=0 gitgh push -q -f "https://github.com/$repo.git" gh-pages
    echo "published to $url (GitHub Pages may take a minute)"
fi
