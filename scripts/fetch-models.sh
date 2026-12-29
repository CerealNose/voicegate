#!/usr/bin/env bash
# Download tinyasr model files for the voicegate worker, verify them, and unpack them.
#
#   scripts/fetch-models.sh <dest_dir> <lang|model-id|auto>...
#
#   scripts/fetch-models.sh /models/tinyasr en          # English (en-ru-uk)
#   scripts/fetch-models.sh /models/tinyasr en de fr    # en-ru-uk, fr-de and tinylid
#   scripts/fetch-models.sh /models/tinyasr auto        # every recognizer + tinylid
#
# Files come from Hugging Face at the commit pinned in models/manifest.toml (never `main`).
# Each download is checked against the sha256 recorded there, then unpacked and checked
# again. A file that does not match is deleted and the script exits non-zero. Files
# already in <dest_dir> with the right hash are not downloaded again.
#
# The script writes <dest_dir>/tinyasr.lock.toml, which the worker reads at startup.
#
# Needs: bash, curl, gzip, awk, and sha256sum or shasum.
# Environment: VOICEGATE_MODEL_MANIFEST overrides the manifest path.

set -euo pipefail

die() {
  echo "fetch-models: $*" >&2
  exit 1
}

usage() {
  sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//' >&2
  exit 2
}

[ "$#" -ge 2 ] || usage
case "$1" in -h | --help) usage ;; esac

dest=$1
shift

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
manifest=${VOICEGATE_MODEL_MANIFEST:-"$script_dir/../models/manifest.toml"}
[ -f "$manifest" ] || die "manifest not found: $manifest"

for tool in curl gzip awk; do
  command -v "$tool" >/dev/null 2>&1 || die "$tool is required"
done
if command -v sha256sum >/dev/null 2>&1; then
  sha256() { sha256sum "$1" | awk '{print $1}'; }
elif command -v shasum >/dev/null 2>&1; then
  sha256() { shasum -a 256 "$1" | awk '{print $1}'; }
else
  die "sha256sum or shasum is required"
fi

# Flatten the manifest into tab-separated lines:
#   source <key> <value>
#   lang   <code> <model-id>
#   file   <id> <key> <value>      (value unquoted; arrays kept as written)
flat=$(awk '
  function unquote(v) { if (v ~ /^".*"$/) { v = substr(v, 2, length(v) - 2) } return v }
  /^[[:space:]]*(#|$)/ { next }
  /^\[/ {
    section = $0
    sub(/^\[/, "", section); sub(/\][[:space:]]*$/, "", section)
    next
  }
  {
    line = $0
    eq = index(line, "=")
    if (eq == 0) next
    key = substr(line, 1, eq - 1); val = substr(line, eq + 1)
    gsub(/^[[:space:]]+|[[:space:]]+$/, "", key); gsub(/^[[:space:]]+|[[:space:]]+$/, "", val)
    key = unquote(key)
    if (section == "source") print "source\t" key "\t" unquote(val)
    else if (section == "languages") print "lang\t" key "\t" unquote(val)
    else if (section ~ /^files\./) {
      id = substr(section, 7)
      print "file\t" id "\t" key "\t" (val ~ /^\[/ ? val : unquote(val))
    }
  }
' "$manifest")

source_get() { printf '%s\n' "$flat" | awk -F'\t' -v k="$1" '$1 == "source" && $2 == k { print $3; exit }'; }
file_get() { printf '%s\n' "$flat" | awk -F'\t' -v id="$1" -v k="$2" '$1 == "file" && $2 == id && $3 == k { print $4; exit }'; }
file_ids() { printf '%s\n' "$flat" | awk -F'\t' '$1 == "file" { print $2 }' | awk '!seen[$0]++'; }
ids_of_kind() {
  local id
  for id in $(file_ids); do
    if [ "$(file_get "$id" kind)" = "$1" ]; then echo "$id"; fi
  done
}

repo=$(source_get repo)
revision=$(source_get revision)
base_url=$(source_get base_url)
[ -n "$repo" ] && [ -n "$revision" ] && [ -n "$base_url" ] || die "manifest has no [source] repo/revision/base_url"
case "$revision" in main | master | "") die "manifest revision must be a commit, not '$revision'" ;; esac

# Resolve the arguments to recognizer ids
want=()
add() { local x; for x in "${want[@]:-}"; do [ "$x" = "$1" ] && return 0; done; want+=("$1"); }
need_lid=0
if [ "$#" -gt 1 ]; then need_lid=1; fi
for arg in "$@"; do
  case "$arg" in
    auto | all)
      need_lid=1
      for id in $(ids_of_kind asr); do add "$id"; done
      continue
      ;;
  esac
  id=$(printf '%s\n' "$flat" | awk -F'\t' -v k="$arg" '$1 == "lang" && tolower($2) == tolower(k) { print $3; exit }')
  if [ -z "$id" ] && [ "$(file_get "$arg" kind)" = "asr" ]; then
    id=$arg
  fi
  if [ -z "$id" ]; then
    known=$(printf '%s\n' "$flat" | awk -F'\t' '$1 == "lang" { printf "%s ", $2 }')
    die "no tinyasr model for '$arg'. Known language codes: ${known}(or a model id, or 'auto')"
  fi
  add "$id"
done
add silero_vad
if [ "$need_lid" = 1 ]; then add tinylid; fi

mkdir -p "$dest"
dest=$(cd "$dest" && pwd)

tmp_files=()
cleanup() {
  local f
  for f in "${tmp_files[@]:-}"; do
    if [ -n "$f" ]; then rm -f "$f"; fi
  done
}
trap cleanup EXIT

fetch_one() {
  local id=$1 path file sha unpacked_sha out url tmp_gz tmp_out got
  path=$(file_get "$id" path)
  file=$(file_get "$id" file)
  sha=$(file_get "$id" sha256)
  unpacked_sha=$(file_get "$id" unpacked_sha256)
  [ -n "$path" ] && [ -n "$file" ] && [ -n "$sha" ] && [ -n "$unpacked_sha" ] || die "manifest entry '$id' is incomplete"
  out="$dest/$file"

  if [ -f "$out" ] && [ "$(sha256 "$out")" = "$unpacked_sha" ]; then
    echo "ok       $file (already present)"
    return 0
  fi

  url="$base_url/$repo/resolve/$revision/$path"
  tmp_gz=$(mktemp "$dest/.$file.gz.XXXXXX")
  tmp_out=$(mktemp "$dest/.$file.XXXXXX")
  tmp_files+=("$tmp_gz" "$tmp_out")

  echo "fetch    $path @ ${revision:0:12}"
  curl -fL --retry 3 --proto '=https' --tlsv1.2 -sS -o "$tmp_gz" "$url" || die "download failed: $url"

  got=$(sha256 "$tmp_gz")
  if [ "$got" != "$sha" ]; then
    rm -f "$tmp_gz"
    die "sha256 mismatch for $path: got $got, manifest has $sha"
  fi
  gzip -dc "$tmp_gz" >"$tmp_out" || die "cannot unpack $path"
  got=$(sha256 "$tmp_out")
  if [ "$got" != "$unpacked_sha" ]; then
    rm -f "$tmp_out"
    die "sha256 mismatch for unpacked $file: got $got, manifest has $unpacked_sha"
  fi
  rm -f "$tmp_gz"
  chmod 0644 "$tmp_out"
  mv -f "$tmp_out" "$out"
  echo "verified $file"
}

for id in "${want[@]}"; do
  fetch_one "$id"
done

# Write the lock file from every manifest file present in dest with the right hash
lock="$dest/tinyasr.lock.toml"
tmp_lock=$(mktemp "$dest/.tinyasr.lock.XXXXXX")
tmp_files+=("$tmp_lock")
installed=()
for id in $(file_ids); do
  f="$dest/$(file_get "$id" file)"
  if [ -f "$f" ] && [ "$(sha256 "$f")" = "$(file_get "$id" unpacked_sha256)" ]; then
    installed+=("$id")
  fi
done
is_installed() { local x; for x in "${installed[@]:-}"; do [ "$x" = "$1" ] && return 0; done; return 1; }

{
  echo "# Written by scripts/fetch-models.sh from models/manifest.toml. Do not edit."
  echo "repo = \"$repo\""
  echo "revision = \"$revision\""
  echo
  echo "[languages]"
  printf '%s\n' "$flat" | awk -F'\t' '$1 == "lang" { print $2 "\t" $3 }' | while IFS=$'\t' read -r code id; do
    if is_installed "$id"; then printf '"%s" = "%s"\n' "$code" "$id"; fi
  done
  for id in "${installed[@]:-}"; do
    [ -n "$id" ] || continue
    echo
    echo "[[files]]"
    echo "id = \"$id\""
    echo "kind = \"$(file_get "$id" kind)\""
    echo "source = \"$(file_get "$id" path)\""
    echo "file = \"$(file_get "$id" file)\""
    echo "sha256 = \"$(file_get "$id" sha256)\""
    echo "unpacked_sha256 = \"$(file_get "$id" unpacked_sha256)\""
    langs=$(file_get "$id" languages)
    if [ -n "$langs" ]; then echo "languages = $langs"; fi
  done
} >"$tmp_lock"
chmod 0644 "$tmp_lock"
mv -f "$tmp_lock" "$lock"
echo "wrote    $lock (${#installed[@]} files, revision ${revision:0:12})"
