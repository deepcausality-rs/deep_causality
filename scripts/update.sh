#
# SPDX-License-Identifier: MIT
# Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
#
set -o errexit
set -o nounset
set -o pipefail

# DC_UPDATE_MODE selects how far the update reaches:
#
#   latest      The default, and what `make update` and the daily dependency pull request
#               (.github/workflows/deps_update.yml) run. The newest release of every dependency,
#               majors included: `cargo upgrade --incompatible` and `pnpm update --latest`.
#   compatible  Only releases the current version requirements already admit: `cargo update` and
#               `pnpm update`.
DC_UPDATE_MODE="${DC_UPDATE_MODE:-latest}"
case "${DC_UPDATE_MODE}" in
    latest)
        DC_PNPM_UPDATE=(pnpm -r update --latest)
        ;;
    compatible)
        DC_PNPM_UPDATE=(pnpm -r update)
        ;;
    *)
        command echo "ERROR: DC_UPDATE_MODE must be 'latest' or 'compatible', not '${DC_UPDATE_MODE}'."
        exit 1
        ;;
esac

command echo ""
command echo "Checking cargo update"

# `cargo upgrade` is `cargo-edit`, which no Rust toolchain ships and `scripts/install_deps.sh` does
# not install. Under `set -o errexit` a bare call ends `make update` on "no such subcommand", and
# the website updates below — the part that most often has work to do — never run. Skipped with an
# actionable message instead, the same way pnpm is below.
if [ "${DC_UPDATE_MODE}" = compatible ]; then
    command echo "Compatible mode; Cargo.toml requirements stay as they are."
elif command -v cargo-upgrade >/dev/null 2>&1; then
    command cargo upgrade --incompatible
else
    command echo "cargo-upgrade not found; skipping the Rust dependency update."
    command echo "Install it with: cargo install cargo-edit --locked"
fi

command echo ""
command echo "Checking for rustup stable update"
command rustup update stable

command echo ""
command echo "Checking crate updates"
command cargo update

# ---------------------------------------------------------------------------------------------
# pnpm projects: websites and videos
# ---------------------------------------------------------------------------------------------
#
# Every directory under website/ and video/ holding a package.json is an independent pnpm project
# with its own lockfile; website/web_design has none and is skipped. A project is either a single
# package or a pnpm workspace (video/cfd), so the update runs with `-r`, which in a single-package
# project selects that package alone.
#
# Each project runs these steps in order:
#
#   1. `pnpm -r update`, with `--latest` in latest mode, updates every dependency not held below.
#   2. scripts/sync_pnpm_overrides.mjs moves each override in pnpm-workspace.yaml to the exact
#      version a direct dependency now pins; `pnpm update` moves the pins but never the overrides.
#   3. `pnpm install` re-resolves the lockfile under the synced overrides. `--no-frozen-lockfile`
#      because pnpm freezes the lockfile by default when CI is set.
#   4. A frozen install in a scratch copy holding only the manifests, lockfile and workspace file
#      checks the lockfile the way the Cloudflare deploy does. In the project directory itself pnpm
#      sees an installed node_modules, reports "Already up to date" and compares nothing.
#   5. A website runs `pnpm build`, `pnpm check` and, where it defines it, `pnpm check:tokens`.
#      A video runs `check` in every workspace package that defines one. video/drone_failsafe
#      defines none: its typecheck reads src/data/*.json, which `pnpm data` generates from traces
#      the Rust examples record, so there step 4 is the last check.
#
# A failing step leaves a decision this script cannot make: a major with a breaking change, a peer
# conflict, or two dependencies pinning different versions of one overridden package. The project
# is restored to the state it started in and the update aborts, naming the project and the step.
#
# The restore covers every package.json of the project, pnpm-lock.yaml and pnpm-workspace.yaml.
# pnpm writes to all of them: the manifests and the lockfile carry the versions, and pnpm appends
# accepted-early releases to minimumReleaseAgeExclude in the workspace file. node_modules is
# reconciled with the restored lockfile by a plain `pnpm install`.

# Packages the bulk update must leave alone, passed to pnpm as negated selectors. The holds apply
# to every project, the videos included.
#
# typescript: TypeScript 7 ships the native compiler, which does not expose the programmatic API
# @astrojs/language-server uses, so `astro check` aborts on it. @astrojs/check declares
# `typescript: "^5.0.0 || ^6.0.0"` to match. Tracked at withastro/roadmap#1321; until that lands,
# the sites stay on 6.x and `pnpm outdated` reports typescript as behind on every one of them.
DC_NPM_HELD=(typescript)

DC_REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

if ! command -v pnpm >/dev/null 2>&1; then
    command echo ""
    command echo "pnpm not found; skipping the website and video updates. Install it with: npm install -g pnpm"
else
    DC_UPDATE_ARGS=()
    for DC_HELD in "${DC_NPM_HELD[@]}"; do
        DC_UPDATE_ARGS+=("!${DC_HELD}")
    done

    DC_SCRIPTS_DIR="${DC_REPO_DIR}/scripts"
    DC_SNAPSHOT_DIR="$(mktemp -d)"
    trap 'rm -rf "${DC_SNAPSHOT_DIR}"' EXIT

    # Prints, relative to the current project directory, every file pnpm may rewrite there: each
    # tracked package.json of the workspace, the lockfile and the workspace file. .npmrc rides along
    # for the lockfile check.
    dc_manifests() {
        local file
        { printf '%s\n' package.json pnpm-lock.yaml pnpm-workspace.yaml .npmrc
          git ls-files -- '*package.json'; } | sort -u | while read -r file; do
            if [ -f "${file}" ]; then
                printf '%s\n' "${file}"
            fi
        done
    }

    # Restores the project's snapshot, reconciles node_modules with it and ends the update, naming
    # the project and the failed step.
    dc_abort() {
        ( cd "${DC_SITE_PATH}" && tar -xf "${DC_SNAPSHOT}" && pnpm install ) || true
        command echo ""
        command echo "ERROR: ${DC_SITE}: '${DC_STEP}' failed; see its output above."
        command echo "${DC_SITE} is restored to its state before the update. Projects updated"
        command echo "before it keep their update; projects after it were not attempted."
        command echo ""
        command echo "To update it by hand, from ${DC_SITE}:"
        command echo "  pnpm -r outdated                   list what is behind"
        command echo "  pnpm add <pkg>@<version>           take one package at a time, in the package declaring it"
        command echo "  then re-run '${DC_STEP}' and the steps after it to confirm"
        exit 1
    }

    # Runs one step in the project directory; a failure aborts the update.
    dc_step() {
        DC_STEP="$1"
        shift
        ( cd "${DC_SITE_PATH}" && "$@" ) || dc_abort
    }

    # The frozen install the Cloudflare deploy runs, in a scratch copy without node_modules.
    dc_check_lockfile() {
        local scratch
        scratch="$(mktemp -d "${DC_SNAPSHOT_DIR}/lockfile.XXXXXX")"
        dc_manifests | tar -cf - -T - | tar -xf - -C "${scratch}" &&
            ( cd "${scratch}" && pnpm install --frozen-lockfile --lockfile-only )
    }

    for DC_SITE_PATH in "${DC_REPO_DIR}"/website/*/ "${DC_REPO_DIR}"/video/*/; do
        [ -f "${DC_SITE_PATH}package.json" ] || continue
        DC_SITE="${DC_SITE_PATH#"${DC_REPO_DIR}/"}"
        DC_SITE="${DC_SITE%/}"
        DC_SNAPSHOT="${DC_SNAPSHOT_DIR}/${DC_SITE//\//_}.tar"

        command echo ""
        command echo "Updating ${DC_SITE}"

        # Snapshot every file pnpm may rewrite, so a failed attempt leaves nothing behind.
        ( cd "${DC_SITE_PATH}" && dc_manifests | tar -cf "${DC_SNAPSHOT}" -T - )

        dc_step "${DC_PNPM_UPDATE[*]}" "${DC_PNPM_UPDATE[@]}" ${DC_UPDATE_ARGS[@]+"${DC_UPDATE_ARGS[@]}"}
        dc_step "sync overrides" node "${DC_SCRIPTS_DIR}/sync_pnpm_overrides.mjs" .
        dc_step "pnpm install" pnpm install --no-frozen-lockfile
        dc_step "frozen lockfile check" dc_check_lockfile
        case "${DC_SITE}" in
            website/*)
                dc_step "pnpm build" pnpm build
                dc_step "pnpm check" pnpm check
                if grep -q '"check:tokens"' "${DC_SITE_PATH}package.json"; then
                    dc_step "pnpm check:tokens" pnpm check:tokens
                fi
                ;;
            video/*)
                dc_step "pnpm -r check" pnpm -r --if-present check
                ;;
        esac

        command echo "${DC_SITE}: updated"
    done
fi
