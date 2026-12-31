# Dot Runtime

A lightweight, independent live status dashboard for your own ChatGPT Dot.
See enrolled local and cloud subagents, models and reasoning settings,
observed task status, verified findings, and current concurrency. A local
clock, Chinese/English, and light/dark/system themes are included.

**Not an official OpenAI product.** Dot Runtime is a read-only viewer of
opted-in status reports. It does not authenticate to or directly subscribe
to the private ChatGPT Dot cloud runtime, and cannot discover every
background task automatically.

## Model and reasoning fields

Model name and reasoning effort are optional. An inherited/default dispatch
may not expose its actual model or effort; in that case the corresponding
fields remain blank. This is not a task failure or a disconnected dashboard.
An explicitly selected configuration may be reported as such; it is not
independent proof of the model's actual internal execution. Never infer
unknown settings or imply that every task exposes this metadata.

## Run locally

Requires Python 3.9+ and a modern browser. No package installation, database,
model key or external server.

```sh
python3 serve.py
```

Open http://127.0.0.1:56420/. To change the port, use
`python3 serve.py --port 56421`. Keep the process running while viewing.

Read [CONNECT.md](CONNECT.md) for the one-time instruction to give your
own Dot and report format. The first launch intentionally has no private
data and no claimed live agent. The interface follows browser locale and
system theme; switches are at the bottom.

The dashboard only listens on 127.0.0.1. No HTTP writes, external
requests, telemetry or persistent credentials. Status files are ignored
by Git. Never open the service to a network or publish task snapshots.
Access to the local reporting folder is the authorization boundary.

## 中文

独立的 ChatGPT Dot 状态只读面板。显示已接入的本地与云端子 Agent、
任务阶段、模型与档位、并发数及已核实成果。支持本地时钟、中英文、
深色/浅色/跟随系统、真实状态推送。

不需要安装依赖、API 密钥、数据库或外部服务器。使用 Python 3.9+
启动 `python3 serve.py` 后打开本机地址即可。首次接入时按
[CONNECT.md](CONNECT.md) 里的指令授权自己的 Dot 回传状态；
未经接入的云端任务不会被自动发现。本项目不是 OpenAI 官方产品，
也不使用非公开的云端接口。连接绿点仅指已收到状态回传并且本地事件流正常。

模型名称与推理档位为可选字段。继承默认配置的任务可能没有返回实际模型或
推理档位，此时对应字段留空，不代表任务失败或面板断开。明确指定的配置
可以如实上报，但不等于独立验证了模型内部的实际执行。禁止猜测未知字段，
也不保证每个任务都能提供这些信息。

## Tests

```sh
python3 -m unittest -v
```

MIT license.
