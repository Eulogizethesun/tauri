#!/bin/bash
# Tauri OpenHarmony 自动化测试脚本
# 流程：HAR重建 → prerequisites → cargo tauri ohos build → hdc install → aa start → 等待 → 拉取报告 → 分析
#
# 原 `cargo tauri ohos run` 一步化拆为三步分离：
#   Step 2: cargo tauri ohos build --device-type desktop --features prod
#           产物: gen/ohos/entry_{form}/build/default/outputs/default/entry_{form}-default-signed.hap
#   Step 3: hdc -t <SN> shell bm uninstall -n com.tauri.api   (卸旧)
#           hdc -t <SN> install <WIN_HAP>                     (装新，带 false-success 检测)
#   Step 4: hdc -t <SN> shell aa start -b com.tauri.api -a EntryAbility  (启动)
# build 不需设备 SN；install/launch 用 DEVICE_SN。便于只重 install/launch 抓日志。

set -e
set -o pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Read CLI params BEFORE sourcing env.sh (env.sh sets default which would shadow $2)
DEVICE_SN="${DEVICE_SN:-$1}"
# $2 takes priority over inherited OHOS_DEVICE_TYPE (fixes stale parent shell value)
if [ -n "$2" ]; then
    OHOS_DEVICE_TYPE="$2"
fi
export OHOS_DEVICE_TYPE

source "$SCRIPT_DIR/env.sh"
source "$SCRIPT_DIR/prerequisites.sh"

OHOS_PROJECT="$PROJECT_ROOT/examples/api/src-tauri/gen/ohos"
APP_JSON="$OHOS_PROJECT/AppScope/app.json5"
# `|| true` keeps a missing file / no match from aborting silently under
# `set -e` + `pipefail`; report the failure explicitly instead.
BUNDLE_NAME=$(grep -m1 -o '"bundleName"[[:space:]]*:[[:space:]]*"[^"]*"' "$APP_JSON" | sed 's/.*"bundleName"[[:space:]]*:[[:space:]]*"//;s/"//' || true)
if [ -z "$BUNDLE_NAME" ]; then
    echo "ERROR: could not read bundleName from $APP_JSON" >&2
    exit 1
fi
REPORT_DEVICE_PATH="/data/app/el2/100/base/$BUNDLE_NAME/cache/test-report.md"
REPORT_LOCAL="$PROJECT_ROOT/examples/api/test-report.md"
REPORT_LOCAL_WIN=$(echo "$REPORT_LOCAL" | sed 's|^/\(.\)/|\U\1:\\|; s|/|\\|g')
# 轮询总时长（秒）。套件跑完的标志是报告 footer "*Report generated at end of
# test run.*"，283 例约 45-60s、595 例 >90s，180s 兜底足够；按 5s 间隔轮询。
WAIT_SECONDS="${WAIT_SECONDS:-180}"

# HAP 产物路径（cargo tauri ohos build 输出，见 build-ohos.sh）
ENTRY_MODULE="entry_${OHOS_DEVICE_TYPE:-desktop}"
SIGNED_HAP="$OHOS_PROJECT/${ENTRY_MODULE}/build/default/outputs/default/${ENTRY_MODULE}-default-signed.hap"
# Git Bash → Windows 路径（hdc install 需要 Windows 格式）
SIGNED_HAP_WIN=$(echo "$SIGNED_HAP" | sed 's|^/\(.\)/|\U\1:\\|; s|/|\\|g')

echo "=== Tauri OpenHarmony Auto Test ==="
echo "Bundle: $BUNDLE_NAME"
echo "Device: ${DEVICE_SN:-auto-detect}"
echo "Device Type: ${OHOS_DEVICE_TYPE:-desktop}"
echo ""

# Step 0: Rebuild openharmony-ability HARs if sources changed
# openharmony-ability #145 split the aggregate `ability.har` into per-plugin
# HARs under `dist/` (produced by `pnpm run pack`); the core artifact is the
# `ohos-rs-ability-<version>.har` that is not a `-plugin-` package.
ABILITY_ROOT="$PROJECT_ROOT/../openharmony-ability"
# Select the newest packed core HAR by version, mirroring the CLI's
# `core_har_in` (`has_packed_har_version` rejects the `<version>` placeholder
# and an empty version; `sort_by_har_version` orders by semver, not mtime).
# GNU `sort -V` alone ranks `1.0.0.har` below `1.0.0-beta.2.har`, so the script
# sorts by zero-padded core numbers plus a prerelease key where a release is
# represented by the `zzrelease` sentinel (ranks after `beta.N`/`rc.N`/etc.).
# This is exact for the `x.y.z` / `x.y.z-beta.N` shapes `pnpm run pack`
# produces; mixed or unusual prerelease identifiers (`alpha.beta`, build
# metadata) are not given full semver precedence because this value only feeds
# the freshness check below. There is no un-versioned fallback: `pnpm run pack`
# never produces `dist/ohos-rs-ability.har` and the CLI rejects it.
ABILITY_HAR="$(ls "$ABILITY_ROOT"/dist/ohos-rs-ability-*.har 2>/dev/null | grep -v -- '-plugin-' | grep -v '<' | grep -Ev '/ohos-rs-ability-\.har$' | awk '{
    name = $0
    sub(/^.*ohos-rs-ability-/, "", name)
    sub(/\.har$/, "", name)
    core = name
    pre = ""
    dash = index(name, "-")
    if (dash > 0) {
        core = substr(name, 1, dash - 1)
        pre = substr(name, dash + 1)
    }
    split(core, nums, ".")
    printf "%010d%010d%010d\t%s\t%s\n", nums[1], nums[2], nums[3], (pre == "" ? "zzrelease" : pre), $0
  }' | sort -t "$(printf '\t')" -k1,1 -k2,2V | tail -1 | cut -f3 || true)"

if [ -d "$ABILITY_ROOT" ]; then
    ABILITY_CHANGED=false
    if [ ! -f "$ABILITY_HAR" ]; then
        ABILITY_CHANGED=true
    else
        # Check if any source file is newer than the packed core HAR.
        # `-print -quit` stops find at the first match itself (no `| head -1`,
        # whose SIGPIPE would trip `pipefail`); `|| true` keeps a missing
        # source directory (find exits non-zero) from aborting the script.
        NEWER=$(find "$ABILITY_ROOT/native_ability/src" "$ABILITY_ROOT/crates" "$ABILITY_ROOT/plugins" -newer "$ABILITY_HAR" -type f -print -quit 2>/dev/null || true)
        if [ -n "$NEWER" ]; then
            ABILITY_CHANGED=true
        fi
    fi

    if [ "$ABILITY_CHANGED" = true ]; then
        echo ">>> Step 0: Rebuilding openharmony-ability HARs (pnpm run pack)..."
        pushd "$ABILITY_ROOT" > /dev/null
        if ! pnpm run pack 2>&1 | tail -5; then
            popd > /dev/null
            echo "ERROR: pnpm run pack failed in $ABILITY_ROOT — refusing to continue with stale HARs." >&2
            exit 1
        fi
        popd > /dev/null
        echo "    HARs rebuilt; cargo tauri ohos build (Step 2) syncs them — no manual ohpm install."
    else
        echo ">>> Step 0: openharmony-ability HARs are up-to-date, skipping."
    fi
fi

# Step 1: Prerequisites (pnpm install / build:api / 插件 dist-js / ACL)
echo ""
echo ">>> Step 1: Prerequisites..."
ohos_prerequisites

# Step 2: cargo tauri ohos build (纯编译，不需设备)
#   - 前端构建由 beforeBuildCommand 触发，继承 VITE_AUTOTEST=true
#   - examples/api 专属：--features "prod devtools" (tauri/custom-protocol +
#     tauri/devtools)。devtools 必带：否则 CDP 相关套件整体 INFRA 红。
#   - TAURI_OHOS_SKIP_DEVECO_SCRIPT=1 由 cargo tauri ohos CLI 自动设置，禁用 tauriPlugin TCP 回调
echo ""
echo ">>> Step 2: cargo tauri ohos build (device_type=${OHOS_DEVICE_TYPE:-desktop})..."
export VITE_AUTOTEST=true
export OHOS_DEVICE_TYPE="${OHOS_DEVICE_TYPE:-desktop}"
export TAURI_BUILD_FEATURES="prod devtools"
SRC_TAURI="$PROJECT_ROOT/examples/api/src-tauri"
BUILD_ARGS=(ohos build --device-type "${OHOS_DEVICE_TYPE:-desktop}" --features "prod devtools")
(cd "$SRC_TAURI" && cargo tauri "${BUILD_ARGS[@]}")

# 验证 build 产物（signed HAP 必须存在，否则后续 install 无意义）
if [ ! -f "$SIGNED_HAP" ]; then
    echo "ERROR: Build failed — signed HAP not found at:"
    echo "  $SIGNED_HAP"
    echo "若签名未配置，在 build-profile.json5 中配置 signingConfigs 或设置 OHOS_KEYSTORE_FILE 等 env。"
    exit 1
fi
echo "    HAP: $SIGNED_HAP"

# Step 3: hdc install (卸旧 → 装新，带 false-success 检测)
#   hdc install 失败时可能仍返回 0（如签名不匹配、空间不足），必须解析 stdout 的
#   "msg" 字段判断真实结果。device SN 缺省时 hdc 自动选单设备。
#   多设备时用 -t <SN> 指定；单设备省略 -t。
echo ""
echo ">>> Step 3: hdc install..."
if [ -n "$DEVICE_SN" ]; then
    HDC_T=(hdc -t "$DEVICE_SN")
else
    HDC_T=(hdc)
fi

echo "    Uninstalling old bundle ($BUNDLE_NAME)..."
"${HDC_T[@]}" shell bm uninstall -n "$BUNDLE_NAME" 2>&1 | tr -d '\r' || true

echo "    Installing HAP..."
# `set +e` around the capture: `pipefail` would otherwise abort on a non-zero
# hdc exit before the false-success diagnostics below can run.
set +e
INSTALL_RAW=$("${HDC_T[@]}" install "$SIGNED_HAP_WIN" 2>&1)
INSTALL_RC=$?
set -e
INSTALL_OUT=$(printf '%s\n' "$INSTALL_RAW" | tr -d '\r' || true)
echo "$INSTALL_OUT"
if [ "$INSTALL_RC" -ne 0 ]; then
    echo "ERROR: hdc install exited with code $INSTALL_RC."
    echo "常见原因: 设备未连接 / 签名不匹配 / 空间不足 / bundleName 冲突 / 权限降级。"
    exit 1
fi
# false-success 检测：hdc install 返回 0 但实际失败（msg 含 error/failed/false）
if echo "$INSTALL_OUT" | grep -qiE 'error|failed|false|install.*fail|not enough|signature'; then
    echo "ERROR: hdc install failed (false-success: exit 0 but msg indicates failure)."
    echo "常见原因: 签名不匹配 / 空间不足 / bundleName 冲突 / 权限降级。"
    exit 1
fi
# 成功标志：含 "msg" 且无 error，或显式 "successfully"
if ! echo "$INSTALL_OUT" | grep -qiE 'success|msg.:.*operation|install.*finish'; then
    echo "WARNING: install stdout 未见明确成功标志，可能仍 OK，继续后续步骤。"
fi

# Step 4: aa start (启动 EntryAbility)
echo ""
echo ">>> Step 4: aa start (launch EntryAbility)..."
# 启动前清掉设备旧报告——防陈旧 footer 让 Step 5 轮询误判"套件已跑完"
"${HDC_T[@]}" shell "rm -f $REPORT_DEVICE_PATH" 2>&1 | tr -d '\r' || true
set +e
START_RAW=$("${HDC_T[@]}" shell aa start -b "$BUNDLE_NAME" -a EntryAbility 2>&1)
START_RC=$?
set -e
START_OUT=$(printf '%s\n' "$START_RAW" | tr -d '\r' || true)
echo "$START_OUT"
if [ "$START_RC" -ne 0 ]; then
    echo "ERROR: aa start exited with code $START_RC."
    exit 1
fi
if echo "$START_OUT" | grep -qiE 'error|fail|not.*found'; then
    echo "ERROR: aa start failed."
    exit 1
fi

# Step 5: Poll for test completion (轮询报告 footer，取代固定 sleep)
#   footer "*Report generated at end of test run.*" 由 TestRunner 在 runAll
#   末尾写入——出现即套件真正跑完；轮询避免固定等待截断尾部用例。
echo ""
echo ">>> Step 5: Polling for test completion (up to ${WAIT_SECONDS}s, every 5s)..."
REPORT_DONE=false
for ((i=5; i<=WAIT_SECONDS; i+=5)); do
    sleep 5
    FOOTER=$("${HDC_T[@]}" shell "tail -3 $REPORT_DEVICE_PATH" 2>/dev/null | tr -d '\r' || true)
    if echo "$FOOTER" | grep -q "Report generated at end of test run"; then
        echo "    Suite finished (footer detected after ${i}s)."
        REPORT_DONE=true
        break
    fi
done
if [ "$REPORT_DONE" != true ]; then
    echo "    WARNING: footer not seen within ${WAIT_SECONDS}s — suite may still be running or app failed to start. Pulling whatever exists..."
fi

# Step 6: Pull report (MSYS_NO_PATHCONV=1 prevents Git Bash mangling device paths
# like /data/app/.../com.tauri.api/... into Windows paths)
echo ""
echo ">>> Step 6: Pulling test report..."
rm -f "$REPORT_LOCAL"
# `set +e` around the pull: `pipefail` would otherwise abort on a non-zero
# cmd.exe/hdc exit before the "Failed to pull test report" diagnostics below.
# hdc can also exit 0 after printing `[Fail]`, so the file check stays the
# real success criterion.
set +e
if [ -n "$DEVICE_SN" ]; then
    PULL_RAW=$(MSYS_NO_PATHCONV=1 cmd.exe /c "hdc -t $DEVICE_SN file recv $REPORT_DEVICE_PATH $REPORT_LOCAL_WIN" 2>&1)
    PULL_RC=$?
else
    PULL_RAW=$(MSYS_NO_PATHCONV=1 cmd.exe /c "hdc file recv $REPORT_DEVICE_PATH $REPORT_LOCAL_WIN" 2>&1)
    PULL_RC=$?
fi
set -e
printf '%s\n' "$PULL_RAW" | tr -d '\r' || true

if [ ! -f "$REPORT_LOCAL" ]; then
    echo "ERROR: Failed to pull test report from device (hdc file recv exit code $PULL_RC)."
    echo "Expected at: $REPORT_DEVICE_PATH"
    echo ""
    echo "Try increasing WAIT_SECONDS (current: $WAIT_SECONDS)"
    echo "Or check if the app started correctly on device."
    exit 1
fi

# Step 6b: Stamp provenance into the pulled report (tauri#166 T166D-N4, second
# round): every report must identify the tree it was generated from. HEAD alone
# is not enough when the tree carries uncommitted work (the tested HAP is built
# from the working tree), so we also record the dirty-file count and a sha256
# prefix of `git diff` — after the batch is committed, a report can be matched
# to its commit by re-running `git diff <prev-head> <commit> | sha256sum`.
PROV_HEAD=$(git -C "$PROJECT_ROOT" rev-parse --short=9 HEAD 2>/dev/null || echo unknown)
PROV_DIRTY=$(git -C "$PROJECT_ROOT" status --porcelain 2>/dev/null | grep -cv '^??' || true)
PROV_DIFF=$(git -C "$PROJECT_ROOT" diff 2>/dev/null | sha256sum | cut -c1-16)
{
    echo ""
    echo "---"
    echo "*Provenance: head \`$PROV_HEAD\`, $PROV_DIRTY uncommitted tracked file(s), diff-sha256 \`$PROV_DIFF\`, device $DEVICE_SN, device-type ${OHOS_DEVICE_TYPE:-desktop}, pulled $(date -u +%Y-%m-%dT%H:%M:%SZ)*"
} >> "$REPORT_LOCAL"

# Step 7: Analyze report
echo ""
echo "=== Test Report ==="
echo ""
cat "$REPORT_LOCAL"
echo ""

# Count pass/fail from markdown table (uses emoji markers)
PASS_COUNT=$(grep -c '✅' "$REPORT_LOCAL" || true)
FAIL_COUNT=$(grep -c '❌' "$REPORT_LOCAL" || true)
: "${PASS_COUNT:=0}"
: "${FAIL_COUNT:=0}"

echo "=================================================="
echo "Summary: $PASS_COUNT passed, $FAIL_COUNT failed"

if [ "$FAIL_COUNT" -gt 0 ]; then
    echo ""
    echo "FAILED tests:"
    grep '❌' "$REPORT_LOCAL" | sed 's/|/  /g'
    exit 1
elif [ "$REPORT_DONE" != true ]; then
    # A partial report (footer never appeared) usually means the app was killed
    # mid-suite or the suite hung — treat it as a failure to avoid mistaking a
    # truncated report for all-green (e.g. the 2026-08-27 53/290 false positive).
    echo ""
    echo "ERROR: report incomplete (footer never appeared) — suite was killed or hung."
    echo "Pulled rows: $PASS_COUNT. Treat as FAILURE; check hilog for app death/restart."
    exit 1
else
    echo "ALL TESTS PASSED!"
fi
