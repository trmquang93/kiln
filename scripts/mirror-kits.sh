#!/usr/bin/env bash
# Mirror the two native plugin kits from this monorepo to their own public repositories.
#
#   scripts/mirror-kits.sh [--dry-run] [--push] [--tag vX.Y.Z] [--force-first-sync] [--only ios|android] [--rev <commit>] [--print-remotes]
#
# Default is a dry run: nothing is pushed, every command that would change a remote is printed. `--push` runs them.
# The monorepo stays the source of truth; the mirrors are never edited by hand.
#
#   ios      git subtree split --prefix=hosts/ios/RustCanvasPluginKit       -> github.com/trmquang93/RustCanvasPluginKit
#   android  git subtree split --prefix=hosts/android/rustcanvas-plugin-kit -> github.com/trmquang93/RustCanvasPluginKit-Android
#   Both get scripts/kit-overlay/<kit> added to EVERY split commit: ios = README + .gitignore; android = settings.gradle.kts,
#   the Gradle wrapper, jitpack.yml, and a publishing block appended to the kit's build.gradle.kts, so the mirror root is a
#   standalone Gradle project that JitPack builds. The rewrite is deterministic: the same monorepo commit always gives the
#   same mirror commit.
#
# Idempotent: a mirror already at the split commit, with the tag already on it, is reported and left alone.
# Safe: a push that is not a fast-forward of the mirror's `main` is refused unless --force-first-sync is given (it then
# uses --force-with-lease pinned to the sha shown, and only when the mirror's tree equals the new one, or the mirror is empty);
# a release tag that exists on a different commit is never moved, except under --force-first-sync when its tree is identical.
#
# Credentials: none handled here. Locally git's own credentials are used (https by default; override the URLs with
# MIRROR_IOS_URL / MIRROR_ANDROID_URL). In CI each mirror has its own SSH deploy key (GitHub allows one deploy key per
# repository), loaded by the workflow under distinct ssh Host aliases; MIRROR_IOS_SSH_HOST / MIRROR_ANDROID_SSH_HOST name
# those aliases and make the script use git@<alias>:trmquang93/<repo>.git. `--print-remotes` prints the resolved URLs and exits.
set -euo pipefail

# ---- what is mirrored (variables, so a kit can move without touching the logic) -------------------------------------------
IOS_DIR="${KIT_IOS_DIR:-hosts/ios/RustCanvasPluginKit}"
ANDROID_DIR="${KIT_ANDROID_DIR:-hosts/android/rustcanvas-plugin-kit}"
IOS_OVERLAY="${KIT_IOS_OVERLAY:-scripts/kit-overlay/ios}"
ANDROID_OVERLAY="${KIT_ANDROID_OVERLAY:-scripts/kit-overlay/android}"
# remote URL: explicit MIRROR_*_URL wins; else an ssh Host alias (CI deploy keys); else https
IOS_REPO="trmquang93/RustCanvasPluginKit"
ANDROID_REPO="trmquang93/RustCanvasPluginKit-Android"
mirror_url() { # mirror_url <explicit url> <ssh host alias> <owner/repo>
  if [ -n "$1" ]; then printf '%s' "$1"
  elif [ -n "$2" ]; then printf 'git@%s:%s.git' "$2" "$3"
  else printf 'https://github.com/%s.git' "$3"; fi
}
IOS_URL="$(mirror_url "${MIRROR_IOS_URL:-}" "${MIRROR_IOS_SSH_HOST:-}" "$IOS_REPO")"
ANDROID_URL="$(mirror_url "${MIRROR_ANDROID_URL:-}" "${MIRROR_ANDROID_SSH_HOST:-}" "$ANDROID_REPO")"
BRANCH="${MIRROR_BRANCH:-main}"

PUSH=0 TAG="" FORCE_FIRST=0 ONLY="" REV="HEAD" PRINT_REMOTES=0
while [ $# -gt 0 ]; do
  case "$1" in
    --dry-run) PUSH=0 ;;
    --push) PUSH=1 ;;
    --tag) TAG="${2:?--tag needs a value like v0.1.0}"; shift ;;
    --force-first-sync) FORCE_FIRST=1 ;;
    --only) ONLY="${2:?--only ios|android}"; shift ;;
    --rev) REV="${2:?--rev needs a commit}"; shift ;;
    --print-remotes) PRINT_REMOTES=1 ;;
    -h|--help) sed -n '2,25p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown argument: $1 (see --help)" >&2; exit 2 ;;
  esac
  shift
done
case "$TAG" in ""|v[0-9]*.[0-9]*.[0-9]*) ;; *) echo "--tag must look like v0.1.0, got: $TAG" >&2; exit 2 ;; esac
case "$ONLY" in ""|ios|android) ;; *) echo "--only is ios or android" >&2; exit 2 ;; esac

if [ "$PRINT_REMOTES" = 1 ]; then printf 'ios     %s\nandroid %s\n' "$IOS_URL" "$ANDROID_URL"; exit 0; fi

ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

say() { printf '%s\n' "$*"; }
# Print a command that changes a remote; run it only with --push.
act() { # act <display url> <git args...>   (the real URL is the one placed after "git push")
  local shown="$1"; shift
  say "  \$ git push ${shown} ${*:2}"
  if [ "$PUSH" = 1 ]; then git push "$1" "${@:2}"; fi
}

# ---- overlay: rewrite every split commit with the files the mirror root needs on top of the kit folder ---------------------
# ios: README + .gitignore. android: also a standalone Gradle project (settings, wrapper, jitpack.yml; the publishing block
# in publish.gradle.kts.append is appended to the kit's own build.gradle.kts).
overlay() { # overlay <split tip> <overlay dir> -> prints the rewritten tip
  local tip="$1" OV="$2" c new parents p mapped tree blob f rel mode
  rm -rf "$TMP/map"
  mkdir -p "$TMP/map"
  for c in $(git rev-list --reverse --topo-order "$tip"); do
    export GIT_INDEX_FILE="$TMP/index"
    rm -f "$GIT_INDEX_FILE"
    git read-tree "$c"
    # files that are copied verbatim (the file name decides the mode: gradlew is executable)
    while IFS= read -r f; do
      rel="${f#"$OV"/}"
      case "$rel" in publish.gradle.kts.append) continue ;; esac
      mode=100644; [ -x "$f" ] && mode=100755
      git update-index --add --cacheinfo "$mode,$(git hash-object -w "$f"),$rel"
    done < <(find "$OV" -type f | sort)
    # build.gradle.kts of the kit + the publishing block (only when this commit has the file)
    if [ -f "$OV/publish.gradle.kts.append" ] && git cat-file -e "$c:build.gradle.kts" 2>/dev/null; then
      blob="$( { git show "$c:build.gradle.kts"; cat "$OV/publish.gradle.kts.append"; } | git hash-object -w --stdin )"
      git update-index --cacheinfo "100644,$blob,build.gradle.kts"
    fi
    tree="$(git write-tree)"
    unset GIT_INDEX_FILE
    parents=""
    for p in $(git rev-list --parents -n1 "$c" | awk '{for(i=2;i<=NF;i++)print $i}'); do
      mapped="$(cat "$TMP/map/$p")"; parents="$parents -p $mapped"
    done
    git log -1 --format=%B "$c" > "$TMP/msg"
    new="$(
      GIT_AUTHOR_NAME="$(git log -1 --format=%an "$c")" GIT_AUTHOR_EMAIL="$(git log -1 --format=%ae "$c")" GIT_AUTHOR_DATE="$(git log -1 --format=%aI "$c")" \
      GIT_COMMITTER_NAME="$(git log -1 --format=%cn "$c")" GIT_COMMITTER_EMAIL="$(git log -1 --format=%ce "$c")" GIT_COMMITTER_DATE="$(git log -1 --format=%cI "$c")" \
      git commit-tree "$tree" $parents -F "$TMP/msg"
    )"
    printf '%s' "$new" > "$TMP/map/$c"
  done
  cat "$TMP/map/$tip"
}

# ---- one kit ---------------------------------------------------------------------------------------------------------------
mirror() { # mirror <name> <dir> <overlay dir> <url>
  local name="$1" dir="$2" ov="$3" url="$4" sha remote_main remote_tag
  say "== $name: $dir -> $url"
  [ -d "$dir" ] || { say "  ERROR: $dir is not a directory"; return 1; }
  sha="$(git subtree split --prefix="$dir" "$REV" 2>/dev/null)" || { say "  ERROR: git subtree split failed (is $dir committed in $REV?)"; return 1; }
  say "  split of $dir at $(git rev-parse --short "$REV"): $sha"
  [ -d "$ov" ] || { say "  ERROR: overlay $ov missing"; return 1; }
  sha="$(overlay "$sha" "$ov")"
  say "  + overlay $ov on every commit: $sha"

  remote_main="$(git ls-remote "$url" "refs/heads/$BRANCH" | cut -f1)"
  say "  mirror $BRANCH: ${remote_main:-<empty, no $BRANCH yet>}"
  local lease=""
  if [ "$remote_main" = "$sha" ]; then
    say "  $BRANCH is already at $sha: nothing to push"
  else
    if [ -n "$remote_main" ]; then
      git fetch -q --no-tags "$url" "refs/heads/$BRANCH" 2>/dev/null || true
      if ! git cat-file -e "$remote_main^{commit}" 2>/dev/null; then
        say "  ERROR: cannot read the mirror's $BRANCH ($remote_main): no access?"; return 1
      fi
      if git merge-base --is-ancestor "$remote_main" "$sha"; then
        say "  fast-forward: $(git rev-list --count "$remote_main..$sha") new commit(s)"
      else
        local rt nt; rt="$(git rev-parse "$remote_main^{tree}")"; nt="$(git rev-parse "$sha^{tree}")"
        say "  NOT a fast-forward: the mirror's $BRANCH is not an ancestor of the split (mirror tree $rt, split tree $nt, $( [ "$rt" = "$nt" ] && echo identical || echo DIFFERENT ))"
        if [ "$FORCE_FIRST" != 1 ]; then
          say "  ERROR: refusing. This happens once, for a mirror seeded by hand; re-run with --force-first-sync to replace it (git push --force-with-lease=$BRANCH:$remote_main)."
          return 1
        fi
        if [ "$rt" != "$nt" ]; then
          say "  ERROR: --force-first-sync only replaces a mirror whose content is identical to the new split (nothing is lost); this one differs. Check it by hand."
          return 1
        fi
        lease="--force-with-lease=refs/heads/$BRANCH:$remote_main"
      fi
    fi
    act "$url" "$url" $lease "$sha:refs/heads/$BRANCH"
  fi

  if [ -n "$TAG" ]; then
    remote_tag="$(git ls-remote "$url" "refs/tags/$TAG" | cut -f1)"
    if [ "$remote_tag" = "$sha" ]; then
      say "  tag $TAG is already on $sha: nothing to push"
    elif [ -z "$remote_tag" ]; then
      act "$url" "$url" "$sha:refs/tags/$TAG"
    else
      # an existing tag is moved only to a commit with the same tree (what a consumer builds does not change), and only on --force-first-sync
      git fetch -q --no-tags "$url" "refs/tags/$TAG" 2>/dev/null || true
      if [ "$FORCE_FIRST" = 1 ] && [ "$(git rev-parse "$remote_tag^{tree}" 2>/dev/null)" = "$(git rev-parse "$sha^{tree}")" ]; then
        say "  tag $TAG is on $remote_tag, same tree as the split: moving it onto the mirrored history"
        act "$url" "$url" "--force-with-lease=refs/tags/$TAG:$remote_tag" "$sha:refs/tags/$TAG"
      else
        say "  ERROR: tag $TAG already exists on $remote_tag, not on $sha. A published tag is never moved (use a new version)."
        return 1
      fi
    fi
  fi
}

say "monorepo: $(git rev-parse --short "$REV")  mode: $([ "$PUSH" = 1 ] && echo PUSH || echo "dry run (add --push to run the pushes)")${TAG:+  tag: $TAG}"
status=0
[ "$ONLY" = android ] || mirror ios "$IOS_DIR" "$IOS_OVERLAY" "$IOS_URL" || status=1
[ "$ONLY" = ios ] || mirror android "$ANDROID_DIR" "$ANDROID_OVERLAY" "$ANDROID_URL" || status=1
exit $status
