# Connect your own Dot / 接入自己的 Dot

Dot Runtime is an independent, read-only dashboard for **ChatGPT Dot** work.
It does not create, schedule, control, or inspect models. There is no OpenAI
endorsement, official cloud subscription, or automatic discovery of hidden
tasks. It works with your own Dot voluntarily reporting observed task events
through authorized local computer access.

## One-time setup / 一次接入

1. Download the repository to a folder on your computer. The app uses only
   Python 3.9+ and a browser. No extra packages, account credentials or API key.
2. Ask your own Dot in ChatGPT to read this file in the folder you authorize.
   If local computer access is not enabled, authorize it in ChatGPT first.
3. Ask it to launch `python3 serve.py` in that folder and open the printed
   localhost URL. Leave the local service running.
4. Give your Dot the following instruction. You may save it in its own custom
   behavior instructions if you choose, or provide it as a task instruction.

> Use Dot Runtime as my read-only status panel for the work I authorize.
> Read CONNECT.md from the local project folder I approved. Before each
> enrolled task starts, when you actually create a subagent, when an observed
> state changes, and when it finishes or is interrupted, publish a complete
> observed snapshot using python3 report.py publish, with the JSON on stdin,
> from that same local folder. Do not wait for me to ask for updates. Follow
> the format below. When work runs in Cloud, relay only the verified status
> to the authorized local folder as you receive it. If local access is
> unavailable, report the gap in chat; do not invent a status, access
> private platform endpoints, or promise continuous monitoring. Use null
> for unknown limits or API counts; omit unknown model or reasoning effort.
> Never include passwords, API keys, private prompts, full tool output or
> raw internal identifiers. Results marked verified must actually be checked.
> Keep the dashboard state accurate at the end of the task.

中文：

> 将 Dot Runtime 作为我已授权工作的只读状态面板。读取我授权的本地项目目录中
> 的 CONNECT.md。每次已接入任务开始之前、实际派发子 Agent、观察到状态
> 改变以及任务完成或中断时，主动在该本地目录使用
> python3 report.py publish，通过标准输入提交下方格式的完整真实状态快照，
> 不用等我提醒。云端任务收到可信状态后，回传到已授权的本地目录。
> 若本机不可用，在对话中说明，不虚构状态、不访问非公开平台接口、
> 不承诺持续监控。未知的并发上限或 API 请求数填 null，未知模型和档位省略。
> 不写入密钥、密码、私人提示词、完整工具输出或内部标识。
> 只有实际查验过的成果才能列为已核实。任务结束时同步真实终态。

## Snapshot contract / 状态接口

Run from the project folder:

```sh
python3 report.py publish < snapshot.json
```

The example below describes the schema, not a live task. Do not publish it
as real activity. A legitimate first snapshot can simply record a genuinely
observed idle state.

```json
{
  "schema": "dot-runtime-status-v1",
  "project": "Example task",
  "projectEn": "Example task",
  "phase": "等待任务",
  "phaseEn": "Waiting for task",
  "taskState": "waiting",
  "maxConcurrentAgents": null,
  "realApiCalls": null,
  "agents": [],
  "findings": [],
  "findingsEn": []
}
```

Agent fields: `name`, optional `nameEn`, `model`, `modelEn`, `effort`,
`effortEn`, `location`, `locationEn`, `detail`, `detailEn`, `state`,
`environment` (cloud/mac/local/unknown). States: running, complete, error,
waiting, blocked. Unknown values must not be guessed. If providing bilingual
findings, keep both lists in the same order and length.

Model and reasoning effort may be unavailable for inherited dispatches.
Omit unknown fields rather than guessing; blank fields do not indicate task
failure. If a configuration was explicitly selected, report it accurately as
the selected configuration, not independently verified execution metadata.

模型及推理档位可能因默认继承配置而无法获取。未知字段省略，不猜测；留空
不代表任务失败。明确指定的配置可如实记录为派发配置，而非独立验证过的
内部执行信息。

The reporter validates allowed fields, writes locally and atomically,
and adds a receipt timestamp. The browser receives the newest snapshot
through Server-Sent Events. Only the local writer may update the data;
the browser is read-only. The green status light means the latest local
report was received and the local event stream is connected. It is not
proof of a continuously connected Dot cloud API; if the Dot stops providing
reports, the last-update time stays unchanged. The local service does not
authenticate a cloud sender on its own.

No external provider is contacted. This integration is a reporting
convention, not a platform lifecycle hook or a bypass of plan limits.
