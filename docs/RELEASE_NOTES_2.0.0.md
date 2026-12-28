# 言台 2.0.0

言台（`yanxu-platform`）`2.0.0` 正式全面对齐 **言序 `2.0.0` GA**，将 `v2-preview` 分支上的严格数值类型与现代言序语法适配正式合入主线，并升级 `yanxu-native-sdk` 至 `2.0.0`。

## 主要变更

- **全面对齐言序 2.0.0 GA**：
  - `言序.toml` / `言序.toml.in` 升级至 `版本 = "2.0.0"`、`言序 = ">=2.0.0"`；
  - 合并 `v2-preview` 分支的 `src/主.yx`、`examples/最小窗口.yx` 与 `tests/平台包装.yx` 严格类型改造；
  - 重新基于言序 `2.0.0` 生成 `api/api-v1.json`（`format_version: 2`）与 `docs/API.md`。
- **原生宿主与供应链安全**：
  - `yanxu-native-sdk` 升级至言序 `2.0.0` 正式版提交（`8e8bf6a`），维持稳定的原生扩展 ABI v2；
  - 继续覆盖六目标（Linux x64/arm64、macOS x64/arm64、Windows x64/arm64）原生构建、真实窗口无障碍冒烟与 Release 性能预算门禁。

## 安装示例

```toml
[依赖]
言台 = { 包 = "yanxu-platform", git = "https://github.com/yanxulang/yanxu-platform.git", 修订 = "v2.0.0", 版 = "^2.0" }
```
