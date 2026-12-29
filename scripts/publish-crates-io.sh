#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

crate="aurora-toolkit-core"
execute=0
skip_checks=0

usage() {
    cat <<'EOF'
用法: scripts/publish-crates-io.sh [选项] [crate]

默认只执行预发布检查和 cargo publish --dry-run，不会上传。

选项:
  -p, --package <crate>  要发布的 crate（默认: aurora-toolkit-core）
      --execute          真正发布到 crates.io（上传前要求输入 yes 确认）
      --skip-checks      跳过 scripts/pre-release.sh（仍检查工作树、tag 和 CHANGELOG）
  -h, --help             显示帮助
EOF
}

while (($# > 0)); do
    case "$1" in
        -p|--package)
            [[ $# -ge 2 ]] || {
                echo "错误：$1 缺少 crate 名称" >&2
                exit 2
            }
            crate="$2"
            shift 2
            ;;
        --execute)
            execute=1
            shift
            ;;
        --skip-checks)
            skip_checks=1
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        -*)
            echo "错误：未知选项 $1" >&2
            usage >&2
            exit 2
            ;;
        *)
            crate="$1"
            shift
            ;;
    esac
done

if [[ -n "$(git status --porcelain)" ]]; then
    echo "错误：发布要求工作树干净，请先提交全部改动。" >&2
    git status --short >&2
    exit 1
fi

if ! pkgid="$(cargo pkgid -p "$crate" 2>/dev/null)"; then
    echo "错误：找不到 crate ${crate}。" >&2
    exit 1
fi
version="${pkgid##*@}"

crate_path="${pkgid%%#*}"
crate_path="${crate_path#path+file://}"
crate_path="${crate_path#file://}"
crate_path="${crate_path//%20/ }"
changelog="${crate_path}/CHANGELOG.md"
if [[ ! -f "$changelog" ]] || ! grep -Fq "## [$version]" "$changelog"; then
    echo "错误：${changelog} 不存在或没有当前版本 ## [${version}] 的条目。" >&2
    exit 1
fi

current_tags="$(git tag --points-at HEAD)"
if ! grep -Fxq "v${version}" <<<"$current_tags" &&
    ! grep -Fxq "${crate}-v${version}" <<<"$current_tags"; then
    echo "错误：HEAD 没有匹配 $crate $version 的 tag。" >&2
    echo "期望 tag: v${version} 或 ${crate}-v${version}" >&2
    echo "当前 HEAD 上的 tag: ${current_tags:-无}" >&2
    exit 1
fi

if [[ "$skip_checks" -eq 0 ]]; then
    MSRV="${MSRV:-1.88}" "$ROOT/scripts/pre-release.sh" "$crate"
fi

echo "==> cargo publish -p $crate --dry-run --registry crates-io"
cargo publish -p "$crate" --dry-run --registry crates-io

if [[ "$execute" -eq 0 ]]; then
    echo "==> dry-run 通过，未上传。"
    echo "确认无误后运行: scripts/publish-crates-io.sh --execute -p $crate"
    exit 0
fi

echo "即将发布 $crate $version 到 crates.io。"
read -r -p "输入 yes 确认: " answer || answer=""
if [[ "$answer" != "yes" ]]; then
    echo "已取消发布。" >&2
    exit 1
fi

echo "==> cargo publish -p $crate --registry crates-io"
cargo publish -p "$crate" --registry crates-io
echo "==> 发布完成。"
echo "请检查 https://crates.io/crates/$crate 和 https://docs.rs/$crate"
