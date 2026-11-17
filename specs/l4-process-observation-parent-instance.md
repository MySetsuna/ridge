---
id: L4-PROCESS-OBSERVATION-PARENT-INSTANCE
level: L4
title: 进程观察排除复用父 PID 的过期子进程
status: LOCKED
lifecycle: ACTIVE
parent: L3-RUNTIME-LIVE-CWD-PUSH
code_targets:
  - packages/ridge-core/src/commands/process.rs
test_targets:
  - packages/ridge-core/src/commands/process.rs
  - packages/ridge-kernel/tests/cwd_runtime.rs
acceptance_checks:
  - id: process-observation
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-core
      - commands::process::tests
      - --
      - --test-threads=1
    description: 真实 Windows 子进程归属、旧实例拒绝、CWD 与前台进程回退
  - id: live-cwd-regression
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-kernel
      - --test
      - cwd_runtime
      - --
      - --test-threads=1
    description: 真实 shell CWD 事件、保存、快照与写回失败回归
  - id: lint
    command:
      - npm
      - run
      - lint
    description: 仓库 lint
  - id: typecheck
    command:
      - npm
      - run
      - typecheck
    description: 仓库类型检查
depends_on: []
---

# 进程观察绑定实际父进程实例

已在当前主线及 CHG-133 候选 Kernel 的私有 cmd 复现：Windows 复用已退出父 PID 后，仍存活的旧 git.exe 的数值 PPID 与新 cmd PID 相同。旧 git 创建早于新 cmd 数小时，目录位于本次私有 roots 外；新 cmd 自己执行 cd 输出正确的授权目录。现有 sysinfo 枚举仅比较父 PID，故误选旧进程并触发严格沙箱拒绝，持续观察也未恢复。原始证据保存在 artifacts/docs-mapping-integration/chg139/chg133-cwd-bootstrap-process-observation.json。不得以临时启动等待、路径回退、吞错或扩大 roots 宣称修复。

Windows CWD 与前台进程共同保留现有 shell PID 对应的实际启动实例；枚举中数值父 PID 相符仅作为候选，再复用既有 process_identity 的实例及真实祖先证据。父进程创建必须先于候选子进程，旧 PPID 或无可验证身份均不得作为当前子进程。观察结束复核原父进程与选中子进程实例，失效时不发布旧结果。没有可确认子目录时保持原先读取当前 shell 自身目录的语义；OSC 优先、前台命名策略、协议、保存和根目录校验保持不变。不启动、停止或接管用户进程。

以实际进程测试验证当前真实子进程可接纳、其他进程及变更启动实例拒绝，且前台名称和目录按当前子进程投影。保留真实旧 PPID 复现证据；修复后使用独立 Kernel 和 cmd 即时观察/分屏回归，核对 shell 自报目录、相同 PID/启动身份以及无 roots 扩大。随机未复现样本仅作补充，不当作确定性 PID 复用证明。执行真实 cwd_runtime、npm test/lint/typecheck、stc verify/complete。仅修改此进程观察模块，不覆盖 CHG-133/137 的原生 GUI、服务维护或安装器工作；正式远程与 RDP 尚未恢复。
