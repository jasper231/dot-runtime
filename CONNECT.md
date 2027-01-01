# Connect your own Dot / 接入自己的 Dot

这个目录是你授权 Dot 在本机写入任务摘要的位置。V1 是只读状态面板，不是 Agent 调度器；它不需要 API Key，也不会访问 ChatGPT 的私有接口。  
This standalone V1 dashboard displays only reports your own Dot publishes to the local folder you approve. It does not control models, discover hidden tasks or authenticate a cloud sender.

## 一次接入 / One-time setup

1. 在本机解压目录，按 [README.md](README.md) 启动。在 macOS / Linux 上运行 `python3 serve.py`；Windows 运行 `python serve.py`。 / Start the local server and open the loopback URL it prints.
2. 只授权你自己的 Dot 访问此目录。点击页面「连接我的 Dot」复制指令，或使用下面的同一规则。请先审核规则；保存为自定义指令前由你确认，保留现有内容且不重复添加。 / Grant access to this folder only. Review the rule below or copy it from **Connect my Dot**. If you want to save it to your Dot’s custom instructions, explicitly confirm the save; retain existing instructions.
3. 在自己的 Dot 对话中开始真实任务，核对最新回传时间和任务卡片。没有获准的本机访问时应如实告知，不应伪造运行数据。 / Start a real task in Dot and check the latest report time. Saving a rule is not a platform lifecycle hook; no report means no observed update.

## 接入规则 / Reporting rule

【Dot Runtime 维护与并行协作】读取授权本机目录的 CONNECT.md。任务开始、每次实际派发子 Agent、状态变化、完成、中断及审计/验收时，立即用 python3 report.py publish 回传完整真实快照，无需提醒。每个 Agent 首报及后续回执均包含任务状态、执行环境（Local/Cloud）、模型与档位；区分派发配置与已核验信息，未知明确标记，不猜测。仅向授权本机服务回传；本机不可用如实说明，不上报密钥、私人提示或未经核验的结论。

执行任务时，多agent协作开发并使用当前账号实际允许的最高模型与推理档位，避免重复执行，有依赖的任务按顺序推进。

**English equivalent**

【Dot Runtime maintenance and parallel collaboration】Read CONNECT.md in the authorized local folder. Publish a complete observed snapshot immediately using python3 report.py publish at task start, actual subagent dispatch, state changes, completion, interruption, and audit/acceptance; do not wait for reminders. Every agent first report and subsequent receipt includes task state, execution environment (Local/Cloud), model and reasoning effort. Distinguish selected configuration from verified metadata; mark unknown explicitly, do not guess. Publish only to the authorized local service; report if it is unavailable. Never include secrets, private prompts or unverified findings.

Use parallel agents for development and the highest model/effort actually permitted by the account; avoid duplicate work and run dependent tasks in order.

## 发布快照 / Publish a snapshot

从授权的目录运行，标准输入为 UTF-8 JSON。每次都传完整、最新的实际快照，不上传到第三方。 / Run the reporter in the authorized folder. Supply the entire current snapshot as UTF-8 JSON on stdin.

**macOS / Linux**
```sh
python3 report.py publish < snapshot.json
```

**Windows PowerShell**（由 CMD 处理输入重定向 / CMD handles stdin redirection）
```powershell
cmd /d /c "python report.py publish < snapshot.json"
```
仅安装 Python Launcher 时把命令中的 `python` 换成 `py -3`。 / Substitute `py -3` if needed.

## 字段 / Fields

下面是格式示例，不是实况，不要将它当成真实任务上报。 / Schema illustration only; do not publish as live activity.

```json
{
  "schema": "dot-runtime-status-v1",
  "project": "Example task",
  "projectEn": "Example task",
  "phase": "等待任务",
  "phaseEn": "Waiting for task",
  "taskState": "waiting",
  "mainEnvironment": "unknown",
  "maxConcurrentAgents": null,
  "realApiCalls": null,
  "agents": [],
  "findings": [],
  "findingsEn": []
}
```

- `taskState` 与各 Agent 的 `state` 使用 `waiting`、`running`、`complete`、`error` 或 `blocked`。中断时据实记录结果及简短原因，不要标记完成。 / Report the observed state; describe interruptions rather than claiming completion.
- `mainEnvironment` 和每个子 Agent 的 `environment` 表示工具执行环境：`mac` / `local`、`cloud` 或 `unknown`。执行地点不同于模型推理托管位置。 / Location is where tools run, not the inference provider.
- `agents` 中的每行包含 `name`、`state`、`environment`、`model`、`effort`。可选字段有 `detail`、`location` 以及 `nameEn`、`modelEn`、`effortEn`、`detailEn`、`locationEn`。 / Each agent row records its name, state, execution environment, model and reasoning effort; descriptions and English labels are optional.
- 子 Agent 的派发被接受就回传，之后的快照保留这些字段；环境未知写 `unknown`，未知模型或档位写空字符串。不要为等齐元数据延迟首报，也不要凭读取本地文件、模型名或预期配置推断未核验信息。已选配置不证明后端实际模型。 / Send the first row on accepted dispatch. Unknown model/effort use empty strings; active and finished cards render these as unknown.
- `realApiCalls`、`maxConcurrentAgents` 未知写 `null`，不要把未知写成零，也不要将空闲卡数当成并发上限。 / Use null for unverified counts and limits.
- `findings` 只列已核实的结果；若同时提供 `findingsEn`，长度和顺序须相同。 / Include only checked findings; keep translations aligned.

## 隐私 / Privacy

报告器验证字段并原子写入本地 `status.json`；浏览器通过本机 Server-Sent Events 接收更新。绿灯仅表明最近一次回传成功且本地事件流可用。如果 Dot 停止上报，最近更新时间不会自行前进。  
The browser is read-only. Keep snapshots, logs and intermediate report files out of release archives and version control. Do not include secrets, private prompts, raw internal IDs, tool output or unverified conclusions. The dashboard does not transmit reports to a third party or bypass account limits.
