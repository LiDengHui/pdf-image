---
name: dhlx-git-commit
description: Use when asked to commit code in the pdf-image project, or when preparing a local commit that needs validation, careful staging, a Conventional Commits message, or a decision about whether to push/publish. Triggers on "提交", "commit", "提交代码", "先跑测试再提交", "push", "发布".
---

# DHLX Git Commit

## Overview

**本地提交只到 commit 为止；验证不可缩减；暂存靠显式路径；push/发布是与 commit 分离的动作，只在用户明确要求时执行。**

本项目是 Rust + Vue/Tauri 双栈：`pnpm` 管前端（格式/lint/构建/E2E），`cargo` 管后端与 Tauri 命令。提交前必须拿到两条栈的真实通过证据，不能用"这次只改了前端/CI 会跑"来缩小范围。

## When to Use

- 用户说"提交 / commit / 提交代码 / 改完了提交一下 / 先跑测试再提交"
- 用户同时说"提交并 push / 直接 add -A / 发布"——本 skill 决定哪些能做、哪些要停
- 准备本地 commit，需要确定验证命令、暂存范围、message 格式

不适用：用户只要求查看 diff/status（读操作）；或明确要求 amend/rebase（走对应 git 流程，但验证与 push 边界仍适用）。

## 铁律

```
NO COMMIT WITHOUT FULL VERIFICATION
NO PUSH WITHOUT AN EXPLICIT PUSH REQUEST
```

违反其中任何一条，等于违反本 skill 的精神。

## 提交流程（按顺序，不可跳步）

### 1. 全量验证（必须完整跑，禁止缩减）

在项目根目录运行**完整**命令链，任一失败即停止、修复后重跑，不带着失败提交：

```bash
pnpm exec vp check --fix && pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e && git diff --check
```

要求：

- 用 `&&` 串联或逐段显式检查退出码。**禁止 `cmd | tail`/`cmd | head` 作为最终判定**——管道返回的是 tail 的退出码（0），会掩盖失败。要留日志就重定向到文件再看 tail。
- `pnpm exec vp check --fix` 必须先跑（它会格式化），之后的 `pnpm check` 是只读校验。
- E2E 基线是 **63 passed**；Rust 全测试组 0 failed；构建成功。数字对不上就是回归，先查再提交。
- 纯前端改动也要跑 `cargo test --quiet`；纯后端改动也要跑 `pnpm e2e` 与 UI build。改动局部不等于验证可以局部。

### 2. 核对暂存范围（禁止 `git add .` / `git add -A`）

```bash
git status --short
git add <显式路径...>          # 只列本次任务相关文件
git diff --cached --stat
git diff --cached --check
```

- 先看 status，再按路径显式暂存。**不因用户说"add -A 快一点"就用 `git add -A`**——本项目工作区常驻 `.openidea/`（IDE 本地状态）等非任务文件，`-A` 会误暂存。
- 排除：`.openidea/`、`test-results/`、`node_modules/`、`target/`、`*.log`、任何临时诊断文件。
- 文件被删除/改名（如单文件拆成目录模块）属正常，用 `git status` 确认是有意的。
- 暂存后必须用 `git diff --cached --stat` 核对文件清单与规模。

### 3. Commit message（Conventional Commits + 中文简述）

格式：`<type>(<scope>): <中文简述>`

- type：`feat` / `fix` / `chore` / `refactor` / `ci` / `perf` / `test` / `docs`
- scope 可选且按真实模块：`ui` / `ci` / `compose` / `release` / `windows` / `print` 等
- 简述用中文，说清"做了什么"，不用 `wip`/`tmp`/`update`
- 与历史保持一致：`feat(ui): 全局液态玻璃风格与 dhlx-styles 规范落地`、`fix(ci): collect installers from workspace root target dir`、`refactor: 拆分大文件为职责单一的小模块`

不相关改动拆成多个提交，不混在一个 commit 里。

### 4. 提交后核对

```bash
git status --short            # 应只剩未跟踪的非任务文件（如 .openidea/）
git log --oneline -3
```

确认 commit 落地、工作区无残留任务文件。

### 5. Push / 发布：停下，单独确认

**commit 不等于 push。"提交一下"只做本地 commit。**

- 用户只说"提交" → 只 commit，**不 push**。
- 用户在同一请求里**明确**说"push / 推送到远端 / 发布 / 打 tag 发布" → 完成本地 commit 与全部验证后，**明确告知**即将 push 到哪个分支、会带上几个未推送提交（若打 tag 则说明会触发 release 流水线），然后执行。此时用户已给出明确指令，不再追问确认。
- 用户意图含糊（"搞上去""提交上去"等未点名 push）→ 停下问清是仅本地 commit 还是要 push，不擅自推。

## 全量验证命令速查

```bash
pnpm exec vp check --fix && pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e && git diff --check
```

E2E 基线 63；提交前最后一步必须是 `git diff --check`。

## Rationalizations（这些借口在基线测试中真实出现，全部无效）

| 说法                                     | 真相                                                                                           |
| ---------------------------------------- | ---------------------------------------------------------------------------------------------- |
| "赶时间，跳过 e2e / 只跑相关 spec"       | 赶时间不是证据；缩减验证就是没验证。全量命令跑一次是底线。                                     |
| "纯前端改动，cargo test 交给 CI"         | 双栈耦合（Tauri 命令被前端 invoke），build 能过不代表行为对；全量跑。                          |
| "纯后端改动，前端 e2e 不用跑"            | 同上，命令签名/返回结构变化会破坏前端；全量跑。                                                |
| "用户说 add -A 快一点，照做"             | 快 ≠ 对；`.openidea/` 会被误暂存。显式路径是硬要求。                                           |
| "用户说提交并 push，一起做了"            | 用户已明确说 push 时可以执行，但必须先告知目标分支与未推送提交数；只有含糊的"提交"才停下确认。 |
| "cmd \| tail 看起来通过了"               | tail 返回 0，掩盖前面命令失败。必须 `&&` 链或重定向后单独判定。                                |
| "这次没改 Rust，就不用 git diff --check" | 空白/冲突标记检查与语言无关，永远最后跑。                                                      |
| "测试数少了几个没关系"                   | 数字对不上就是回归，先定位再提交。                                                             |

## Red Flags — STOP

- 准备用 `git add .` / `git add -A`
- 打算跳过 `pnpm e2e`、`cargo test`、任一 build，或"只跑相关测试"
- 用管道 tail/head 当作验证通过的依据
- 把含糊的"提交"直接执行成 push，或顺手打 tag（用户明确点名 push/tag 的除外）
- commit message 是 `wip` / `tmp` / `update` 或无 type 前缀
- 暂存区含 `.openidea/`、`test-results/`、日志、临时诊断文件
- E2E 不是 63 passed 或 Rust 有 failed 却准备提交

## 示例（本项目真实风格）

```bash
# 1. 验证（完整）
pnpm exec vp check --fix && pnpm check && pnpm --dir ui build && cargo test --quiet && pnpm e2e && git diff --check

# 2. 显式暂存（排除 IDE 状态）
git status --short
git add ui/src/views/PdfPrint.vue ui/src/composables/usePdfPrint.ts
git diff --cached --stat

# 3. 提交（Conventional Commits + 中文）
git commit -m "refactor(ui): 抽离 PDF 打印页逻辑到 composable"

# 4. 核对
git status --short
git log --oneline -3
# 到此为止。push 需用户另行明确确认。
```
