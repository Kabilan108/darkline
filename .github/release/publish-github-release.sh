#!/usr/bin/env bash
# publish-github-release.sh <dist>: publishes the release files in <dist> as the GitHub release
# RELEASE_TAG at RELEASE_COMMIT, byte for byte (Deadbolt's and Hex's publish-github-release.sh):
# a draft first, every file uploaded and downloaded again to compare, then published, so an
# install never sees half a release. Dev builds are prereleases, never Latest; stable releases
# are Latest, with RELEASE_NOTES (a file) or GitHub's generated notes. A rerun resumes. GitHub
# makes the tag when the draft is published; a pushed tag must name RELEASE_COMMIT.
#
# Environment: RELEASE_VERSION, RELEASE_CHANNEL, RELEASE_TAG, RELEASE_COMMIT, RELEASE_NOTES,
# GITHUB_REPOSITORY, GH_TOKEN.
. "$(dirname "$0")/lib.sh"

dist=$(posix "$1")
repo=$GITHUB_REPOSITORY
version=$RELEASE_VERSION
tag=$RELEASE_TAG
commit=$RELEASE_COMMIT
[ "$tag" = "v$version" ] || die "The release tag is $tag, not v$version."
case "$RELEASE_CHANNEL" in
  stable) [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "Stable releases are X.Y.Z, not $version." ;;
  dev) [[ "$version" =~ ^0\.0\.0-dev-[0-9]+(\.[0-9]+)?$ ]] || die "Dev builds are 0.0.0-dev-<run>, not $version." ;;
  *) die "Unknown release channel $RELEASE_CHANNEL." ;;
esac
temporary=$(mktemp -d)
trap 'rm -rf "$temporary"' EXIT

# A missing tag is 200 with [] from matching-refs, so any failure stops here instead of reading as "no tag".
refs=$(gh api "repos/$repo/git/matching-refs/tags/$tag" --jq "[.[] | select(.ref == \"refs/tags/$tag\")] | length") ||
  die "Could not look up $tag."
tagged=""
if [ "$refs" != 0 ]; then
  tagged=$(gh api "repos/$repo/commits/$tag" --jq .sha) || die "Could not read the commit $tag names."
fi
[ -z "$tagged" ] || [ "$tagged" = "$commit" ] || die "Tag $tag names $tagged, not $commit."
if ! gh release view "$tag" -R "$repo" --json isDraft > "$temporary/release.json" 2> /dev/null; then
  args=(--draft --target "$commit" --title "$NAME $version")
  if [ "$RELEASE_CHANNEL" = dev ]; then
    args+=(--prerelease --notes "Dev build of $commit.")
  elif [ -n "${RELEASE_NOTES:-}" ]; then
    args+=(--notes-file "$RELEASE_NOTES")
  else
    args+=(--generate-notes)
  fi
  gh release create "$tag" -R "$repo" "${args[@]}"
fi
gh release view "$tag" -R "$repo" --json assets,isDraft > "$temporary/release.json"
upload_and_verify() {
  local name=$1
  local workdir="$temporary/mirror/$name.d"
  mkdir -p "$workdir"
  if ! jq -e --arg name "$name" '.assets | any(.name == $name)' "$temporary/release.json" > /dev/null; then
    gh release upload "$tag" "$dist/$name" -R "$repo" --clobber
  fi
  gh release download "$tag" -R "$repo" --pattern "$name" --dir "$workdir" --clobber
  cmp -s "$dist/$name" "$workdir/$name" || die "GitHub's $name differs from the release bytes."
  rm -rf "$workdir"
}

if [ "${PUBLISH_FINALIZE_ONLY:-0}" != 1 ]; then
  # Upload and verify all release files in parallel (6 workers), then SHA256SUMS last: installs read it first.
  other_assets=$(cd "$dist" && find . -maxdepth 1 -type f ! -name SHA256SUMS | sed 's|^\./||' | LC_ALL=C sort)
  mkdir -p "$temporary/mirror"
  pids=()
  rc=0
  for name in $other_assets; do
    upload_and_verify "$name" &
    pids+=("$!")
    if [ "${#pids[@]}" -ge 6 ]; then
      wait "${pids[0]}" || rc=$?
      pids=("${pids[@]:1}")
    fi
  done
  for pid in "${pids[@]}"; do
    wait "$pid" || rc=$?
  done
  [ "$rc" = 0 ] || exit "$rc"
  if [ -f "$dist/SHA256SUMS" ]; then
    upload_and_verify "SHA256SUMS"
  fi
fi

if [ "${PUBLISH_DRAFT_ONLY:-0}" = 1 ]; then
  exit 0
fi

if [ "$(jq -r .isDraft "$temporary/release.json")" = true ]; then
  if [ "$RELEASE_CHANNEL" = stable ]; then
    gh release edit "$tag" -R "$repo" --draft=false --latest
  else
    gh release edit "$tag" -R "$repo" --draft=false --prerelease --latest=false
  fi
fi
[ "$(gh api "repos/$repo/commits/$tag" --jq .sha)" = "$commit" ] || die "Tag $tag does not name $commit."
echo "https://github.com/$repo/releases/tag/$tag" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
