# 发布检查清单

当前只有 `aurora-toolkit-core` 发布到 crates.io；根包和 `aurora-toolkit-core-ffi`
均为 `publish = false`。每个可发布 crate 在自己的目录维护 `CHANGELOG.md`，当前为
[`crates/toolkit-core/CHANGELOG.md`](crates/toolkit-core/CHANGELOG.md)。

## 1. 发布前准备

1. 确认目标 crate 的版本号符合语义化版本，并同步更新其 `Cargo.toml` 和
   `Cargo.lock`。
2. 更新目标 crate 目录下的 `CHANGELOG.md`：把 `## [未发布]` 改为
   `## [<version>] - YYYY-MM-DD`，并补上本次版本的 compare/release 链接。
3. 确认已登录 crates.io（`cargo login`），并安装 MSRV 工具链：

   ```bash
   rustup toolchain install 1.88
   ```

4. 提交所有改动，保持工作树干净。

## 2. 预发布检查

使用 [`scripts/pre-release.sh`](scripts/pre-release.sh)：

```bash
scripts/pre-release.sh
# 也可以显式指定 crate
scripts/pre-release.sh -p aurora-toolkit-core
```

脚本依次执行：

- `cargo fmt --all -- --check`
- `cargo test --workspace`
- `cargo test --workspace --doc`
- `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo package -p <crate>`
- MSRV 检查：`cargo +1.88 test --workspace`

脚本同时检查工作树是否干净、crate 目录下是否存在 `CHANGELOG.md`，以及其中是否有当前
版本的 `## [<version>]` 条目。MSRV 默认为 `1.88`，可通过环境变量 `MSRV` 覆盖。
本地临时预检可使用 `--allow-dirty`，但正式发布前不要使用。

如果没有使用脚本，也可以按上面列出的命令逐条手动执行；此外还应确认打包内容：

```bash
cargo package -p aurora-toolkit-core --list
```

## 3. 打 tag

在预发布检查全部通过的提交上打 tag 并推送：

```bash
git tag v0.2.2
git push origin v0.2.2
```

当前只有 `aurora-toolkit-core` 发布，沿用 `v<version>` 形式。未来如果有多个 crate
独立发布，建议改用 `<crate>-v<version>` 形式；发布脚本同时接受这两种 tag。

## 4. 发布到 crates.io

先执行 dry-run，不会上传到 crates.io：

```bash
scripts/publish-crates-io.sh
```

确认无误后正式发布：

```bash
scripts/publish-crates-io.sh --execute
```

[`scripts/publish-crates-io.sh`](scripts/publish-crates-io.sh) 会：

1. 检查工作树是否干净、CHANGELOG 是否包含当前版本、HEAD 上是否存在匹配版本号的 tag；
2. 运行预发布检查（可用 `--skip-checks` 跳过）；
3. 执行 `cargo publish -p <crate> --dry-run --registry crates-io`；
4. 仅在 `--execute` 模式下要求输入 `yes` 确认，然后执行
   `cargo publish -p <crate> --registry crates-io`。

若不使用脚本，手动等价命令为：

```bash
cargo publish -p aurora-toolkit-core --dry-run --registry crates-io
cargo publish -p aurora-toolkit-core --registry crates-io
```

## 5. 发布后

- 检查 https://crates.io/crates/aurora-toolkit-core 上的版本、README 和许可证。
- 等待并确认 https://docs.rs/aurora-toolkit-core 构建成功。
- 创建 GitHub Release，附上对应版本的 CHANGELOG 摘要。
