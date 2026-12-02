#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
BIN="${MINICI_BIN:-${REPO_ROOT}/crates/minici/target/release/minici}"
OUTPUT_DIR="${MINICI_PUBLIC_VALIDATION_DIR:-${REPO_ROOT}/test_artifacts/public-validation-$(date -u +%Y%m%dT%H%M%SZ)}"
LIVE_TELEMETRY="${MINICI_PUBLIC_VALIDATION_LIVE_TELEMETRY:-0}"
LIVE_TOKEN="${MINICI_GITHUB_TOKEN:-}"

case "${LIVE_TELEMETRY}" in
  1|true|TRUE|yes|YES) LIVE_TELEMETRY=1 ;;
  *) LIVE_TELEMETRY=0 ;;
esac

unset GITHUB_TOKEN GH_TOKEN MINICI_GITHUB_TOKEN MINICI_KEY MINICI_CLOUD_KEY
unset MINICI_CLOUD_PRICING_API_KEY INFRACOST_API_KEY MINICI_RATES_URL
unset MINICI_SYSTEMONE_URL MINICI_JEV_URL JEV_SYSTEMONE_URL TYPESAFE_API_KEY

if [[ ! -x "${BIN}" ]]; then
  printf 'MiniCI binary is not executable: %s\n' "${BIN}" >&2
  exit 2
fi

for tool in git jq; do
  if ! command -v "${tool}" >/dev/null 2>&1; then
    printf 'Required tool is missing: %s\n' "${tool}" >&2
    exit 2
  fi
done

if [[ "${LIVE_TELEMETRY}" == "1" && -z "${LIVE_TOKEN}" ]]; then
  printf 'Live telemetry requires MINICI_GITHUB_TOKEN (a read-only GitHub token).\n' >&2
  exit 2
fi

mkdir -p "${OUTPUT_DIR}/repos" "${OUTPUT_DIR}/results" "${OUTPUT_DIR}/homes"
{
  printf 'validated_at_utc=%s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  printf 'minici_version=%s\n' "$("${BIN}" --version)"
  printf 'validator_commit=%s\n' "$(git -C "${REPO_ROOT}" rev-parse HEAD)"
  printf 'live_telemetry=%s\n' "${LIVE_TELEMETRY}"
} > "${OUTPUT_DIR}/provenance.txt"

while read -r name slug; do
  [[ -n "${name}" ]] || continue
  repo_dir="${OUTPUT_DIR}/repos/${name}"
  repo_home="${OUTPUT_DIR}/homes/${name}"
  mkdir -p "${repo_home}"

  if [[ ! -d "${repo_dir}/.git" ]]; then
    git clone --quiet --depth 1 --filter=blob:none --sparse \
      "https://github.com/${slug}.git" "${repo_dir}"
  fi
  git -C "${repo_dir}" sparse-checkout set .github/workflows
  head_sha="$(git -C "${repo_dir}" rev-parse HEAD)"
  printf '%s %s\n' "${slug}" "${head_sha}" >> "${OUTPUT_DIR}/provenance.txt"

  HOME="${repo_home}" "${BIN}" breakdown --path "${repo_dir}" --format json --quiet \
    > "${OUTPUT_DIR}/results/${name}-local.json"
  HOME="${repo_home}" "${BIN}" breakdown --repo "${slug}" --format json --quiet \
    > "${OUTPUT_DIR}/results/${name}-remote.json"
  HOME="${repo_home}" "${BIN}" shrink --path "${repo_dir}" --format json \
    > "${OUTPUT_DIR}/results/${name}-shrink.json"
  HOME="${repo_home}" "${BIN}" accelerate --path "${repo_dir}" --format json \
    > "${OUTPUT_DIR}/results/${name}-accelerate.json"
  HOME="${repo_home}" "${BIN}" migrate --path "${repo_dir}" --to github-arm64 --format json \
    > "${OUTPUT_DIR}/results/${name}-migrate.json"
  for result in shrink accelerate migrate; do
    jq -e 'type == "object"' "${OUTPUT_DIR}/results/${name}-${result}.json" >/dev/null
  done

  jq -n \
    --arg repo "${slug}" \
    --arg head_sha "${head_sha}" \
    --slurpfile local "${OUTPUT_DIR}/results/${name}-local.json" \
    --slurpfile remote "${OUTPUT_DIR}/results/${name}-remote.json" \
    '{
      repo: $repo,
      local_head_sha: $head_sha,
      local: {
        workflows: $local[0].total_workflows,
        jobs: $local[0].total_defined_jobs,
        expanded_jobs: $local[0].total_expanded_matrix_jobs,
        provenance: $local[0].provenance_mode
      },
      remote: {
        workflows: $remote[0].total_workflows,
        jobs: $remote[0].total_defined_jobs,
        expanded_jobs: $remote[0].total_expanded_matrix_jobs,
        provenance: $remote[0].provenance_mode
      },
      structural_match: (
        $local[0].total_workflows == $remote[0].total_workflows and
        $local[0].total_defined_jobs == $remote[0].total_defined_jobs and
        $local[0].total_expanded_matrix_jobs == $remote[0].total_expanded_matrix_jobs
      )
    }' > "${OUTPUT_DIR}/results/${name}-parity.json"
  jq . "${OUTPUT_DIR}/results/${name}-parity.json"
  jq -e '.structural_match == true' "${OUTPUT_DIR}/results/${name}-parity.json" >/dev/null

  if [[ -n "$(git -C "${repo_dir}" status --porcelain)" ]]; then
    printf 'A preview command modified the public repository clone: %s\n' "${slug}" >&2
    exit 1
  fi

  if [[ "${LIVE_TELEMETRY}" == "1" ]]; then
    telemetry_dir="${OUTPUT_DIR}/telemetry/${name}"
    telemetry_home="${OUTPUT_DIR}/homes/telemetry-${name}"
    mkdir -p "${telemetry_dir}" "${telemetry_home}"
    MINICI_GITHUB_TOKEN="${LIVE_TOKEN}" HOME="${telemetry_home}" "${BIN}" telemetry pull \
      --repo "${slug}" --path "${telemetry_dir}" --days 30 --max-runs 30 \
      | tee "${OUTPUT_DIR}/results/${name}-telemetry-first.log"
    MINICI_GITHUB_TOKEN="${LIVE_TOKEN}" HOME="${telemetry_home}" "${BIN}" telemetry pull \
      --repo "${slug}" --path "${telemetry_dir}" --days 30 --max-runs 30 \
      | tee "${OUTPUT_DIR}/results/${name}-telemetry-second.log"
    MINICI_GITHUB_TOKEN="${LIVE_TOKEN}" HOME="${telemetry_home}" "${BIN}" breakdown \
      --repo "${slug}" --live --days 30 --max-runs 30 --format json --quiet \
      > "${OUTPUT_DIR}/results/${name}-live-breakdown.json"
    jq '{
      target_path,
      provenance_mode,
      total_workflows,
      total_defined_jobs,
      total_expanded_matrix_jobs,
      monthly_runs,
      phase_shares: .cost_components.build_phase_breakdown
    }' "${OUTPUT_DIR}/results/${name}-live-breakdown.json" \
      > "${OUTPUT_DIR}/results/${name}-live-breakdown-summary.json"

    lockfile="${telemetry_dir}/.minici/telemetry.lock.json"
    if [[ -f "${lockfile}" ]]; then
      jq '{repo_slug, provenance_mode, window_days, api_calls_used, etag_304_hits, observed_runs_in_window, real_phase_shares}' \
        "${lockfile}" > "${OUTPUT_DIR}/results/${name}-telemetry.json"
    else
      jq -n --arg repo "${slug}" \
        '{repo_slug: $repo, provenance_mode: "unavailable", note: "See sync logs for the upstream API response."}' \
        > "${OUTPUT_DIR}/results/${name}-telemetry.json"
    fi
  fi
done <<'REPOSITORIES'
openclaw openclaw/openclaw
deno denoland/deno
ruff astral-sh/ruff
pydantic pydantic/pydantic
nextjs vercel/next.js
REPOSITORIES

jq -s '.' "${OUTPUT_DIR}"/results/*-parity.json > "${OUTPUT_DIR}/summary.json"
printf 'Validation evidence: %s\n' "${OUTPUT_DIR}"
