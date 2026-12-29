#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

crate="aurora-toolkit-core"
allow_dirty=0

usage() {
    cat <<'EOF'
用法: scripts/pre-release.sh [选项] [crate]

选项:
  -p, --package <crate>  要检查的 crate（默认: aurora-toolkit-core）
      --allow-dirty      允许工作树存在未提交改动，仅用于本地预检
  -h, --help             显示帮助

环境变量:
  MSRV                   用于 MSRV 检查的 Rust 工具链（默认: 1.88）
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
        --allow-dirty)
            allow_dirty=1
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

MSRV="${MSRV:-1.88}"

if [[ "$allow_dirty" -eq 0 ]] && [[ -n "$(git status --porcelain)" ]]; then
    echo "错误：工作树不干净，请先提交改动，或使用 --allow-dirty 做本地预检。" >&2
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
if [[ ! -f "$changelog" ]]; then
    echo "错误：未找到 ${changelog}；每个发布 crate 需要维护自己的 CHANGELOG。" >&2
    exit 1
fi
if ! grep -Fq "## [$version]" "$changelog"; then
    echo "错误：${changelog} 中没有当前版本 ## [${version}] 的条目。" >&2
    exit 1
fi

echo "==> 预发布检查：$crate $version"

echo "==> cargo fmt --all -- --check"
cargo fmt --all -- --check

echo "==> cargo test --workspace"
cargo test --workspace

echo "==> cargo test --workspace --doc"
cargo test --workspace --doc

echo "==> cargo doc（将警告视为错误）"
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps

echo "==> cargo clippy --workspace --all-targets -- -D warnings"
cargo clippy --workspace --all-targets -- -D warnings

echo "==> cargo package -p $crate"
if [[ "$allow_dirty" -eq 1 ]]; then
    cargo package -p "$crate" --allow-dirty
else
    cargo package -p "$crate"
fi

echo "==> MSRV 检查（Rust ${MSRV}）"
if ! command -v rustup >/dev/null 2>&1; then
    echo "错误：未安装 rustup，无法检查 MSRV 工具链 ${MSRV}。" >&2
    exit 1
fi
if ! rustup run "$MSRV" rustc --version >/dev/null 2>&1; then
    echo "错误：未安装 Rust 工具链 ${MSRV}。请运行: rustup toolchain install ${MSRV}" >&2
    exit 1
fi
cargo "+$MSRV" test --workspace

echo "==> 预发布检查全部通过。"
