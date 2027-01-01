# Dot Runtime · Rust 桌面版 / Rust desktop

仅向已经授权的本机状态目录写入经过核实的简短任务摘要。无需 API Key；
不要写入密钥、私人提示、原始日志、未经证实的数据或内部标识。本程序是只读显示器，
不会发现、调度或签证 Agent，也不向外网发送快照。绿色状态仅表示本机接收到报告。

Write only checked, minimal summaries to a user-approved local status directory. No credentials,
private prompts, raw logs, internal IDs, or unverified findings. This app is a read-only dashboard,
not a scheduler or authentication service. A green status only indicates the local stream has received a report.

## 双击启动 / Double-click launch

- macOS：双击 `dist/Dot Runtime.app`，无需打开终端、浏览器或安装 Python。关闭应用即关闭其监听服务，数据保留；没有登录自启动。
- Windows：解压 Windows x64 便携 ZIP 后双击 `Dot Runtime.exe`，或用 `packaging/windows.ps1` 原生构建。需要系统提供 WebView2；Windows 实机交互待验收。
- 界面仍为 V1，使用同一套 SSE 数据协议，桌面版「连接我的 Dot」复制下面的双语接入规则。GUI 无 Python 依赖。

## 接入规则（复制内容） / Connection rules (clipboard text)

【DR 真实即时回传】
读取授权本机目录 CONNECT.md，使用规定报告器仅向授权本机 DR 回传完整真实快照。任务开始、子 Agent 实际派发后且执行前、状态或环境变化、完成、中断及验收时立即回传并确认接收。首报包含任务状态、计划执行环境（Local/Cloud）、已选模型及推理档位；首次工具执行即核验实际环境，变化时立即更新。区分计划配置与核验结果，未知明确标记，不猜测、不延迟补报，不泄露秘密或私人提示；服务不可用如实说明。

【动态模型调度】
依据任务复杂度、风险、质量、时效和成本，独立动态选择模型阶位及推理档位，从最低必要配置开始（普通任务优先 Sol，复杂任务必要时升级 Astra），不固定分配、不默认拉满，依执行反馈调整。独立任务按需并行，依赖任务依序执行，避免重复，遵守账户权限和审批边界。

桌面版接入说明：以上规则中的 CONNECT.md 指授权接入文档；本 Rust 桌面版请读取 CONNECT-DESKTOP.md（macOS 应用包 Contents/Resources；Windows 位于应用目录），用实际 dot-runtime-report（Windows 为 dot-runtime-report.exe）查询 status-path，并执行 dot-runtime-report publish < snapshot.json。仅在确认目标为用户授权本机状态文件后发布；成功后通过授权本机 DR 核对最新回传。不要使用旧 Python 回传器代替桌面版回传器。

请在我确认后将这段接入指令保存至自定义指令，保留其他内容，不重复添加。

**English equivalent**

【DR truthful immediate reporting】
Read CONNECT.md in the authorized local folder and use the designated reporter to publish complete, truthful snapshots only to the authorized local DR. Report immediately and confirm receipt at task start, after actual subagent dispatch and before execution, at state or environment changes, completion, interruption, and acceptance. The first report includes task state, planned execution environment (Local/Cloud), selected model and reasoning effort; verify the actual environment on the first tool execution and update immediately whenever it changes. Distinguish planned configuration from verified results; explicitly mark unknowns, do not guess or delay reports, and never disclose secrets or private prompts. Report service unavailability truthfully.

【Dynamic model scheduling】
Independently choose the model tier and reasoning effort based on task complexity, risk, quality, urgency, and cost. Start with the lowest necessary configuration (prefer Sol for routine tasks and escalate to Astra when complex tasks require it), avoid fixed assignments or default maximum settings, and adjust based on execution feedback. Run independent tasks in parallel as needed, sequence dependent tasks, avoid duplication, and comply with account permissions and approval boundaries.

Desktop connection: CONNECT.md in the rules refers to the authorized connection guide. For this Rust desktop version, read CONNECT-DESKTOP.md (macOS app Contents/Resources; Windows application folder), use the actual dot-runtime-report executable (dot-runtime-report.exe on Windows) to query status-path, and run dot-runtime-report publish < snapshot.json. Publish only after verifying the destination is the user-approved local status file, then check receipt through the authorized local DR. Do not substitute the legacy Python reporter for the desktop reporter.

After I confirm, save this connection instruction to custom instructions, keeping other instructions and avoiding duplicates.

## 回传 / Publish

先确认写入目标。默认是当前用户的应用数据目录，不会自动改写旧的 V1 快照。
Rust 回传器在 macOS 应用包的 `Contents/MacOS/dot-runtime-report`，
在 Windows 位于应用旁边的 `dot-runtime-report.exe`。用该程序查询状态文件位置：

```text
dot-runtime-report status-path
dot-runtime-report publish < snapshot.json
```

在 PowerShell 中可通过 CMD 重定向标准输入：
```powershell
cmd /d /c ".\dot-runtime-report.exe publish < snapshot.json"
```

回传格式仍为 V1 的 UTF-8 JSON，schema 仍是 `dot-runtime-status-v1`。
任务状态、实际工具执行地点、模型和推理档位按事实回传。未知模型/档位为空字符串，
未知地点为 `unknown`，未经核验的计数/并发上限为 `null`。派发配置不等于后端实测。
依实际任务复杂度、风险、质量、时效及成本动态选择模型与推理档位；从最低必要配置开始，依据反馈调整，不固定分配，不默认拉满。
这只是文档说明，不会保存或更改任何 Dot 自定义指令。

兼容已有或明确授权的快照：启动桌面二进制时指定 `--status-file ABSOLUTE_PATH`，
应用只读该路径，不会创建、迁移或改写旧文件。发布器也允许同名显式参数；
仅在该目录已获授权时使用。无参数的 GUI 和回传器默认使用同一新状态位置。

## 运行边界 / Lifecycle

应用优先绑定 `127.0.0.1:56428`；若端口已占用，改用空闲的本机端口，
不会接管现有服务。WebView 只加载本机页面，不开外部窗口、不注入远程脚本。
主窗口红色关闭按钮退出程序及监听服务；黄色按钮进入贴边浮窗模式，而非退出。没有登录自启动或系统权限变更。重新打开后会读取最后一个已发布的真实快照；
不会伪造“任务仍在运行”或后台补报。若旧快照显示 running，请看最后回传时间。

Mac 构建为本机 ad-hoc 签名，尚无 Apple Developer ID 签名或公证。Windows 版尚无 Authenticode 签名；正式发行须标明验收及签名边界。
