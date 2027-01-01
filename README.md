# Dot Runtime V1

在浏览器里查看自己的 Dot 正在做什么：主任务处于哪个阶段、哪些子 Agent 正在执行、各自使用什么配置，以及哪些结果已经核实。经典 V1 卡片视图，无连线。

A local, read-only dashboard for work your own ChatGPT Dot reports. See the main task, active and finished subagents, their reported configuration, and checked findings. This is an independent project, not an official OpenAI product.

## 实际任务截图 · A real task

以下两张图来自同一轮 macOS 发布审查，不是演示数据。两位子 Agent 分别复核接入说明和运行本地测试。灰色空位是待命卡，不是已派发的任务。

**执行中 · In progress**

![DR V1 实拍：两项发布审查工作执行中 / Two release checks in progress](assets/dr-v1-real-task.png)

**已完成 · Completed**

![同一次审查完成后的 V1 面板 / The same review after completion](assets/dr-v1-real-complete.png)

Captured on macOS during the documentation audit and native test run. Grey slots are idle placeholders. Local means tools ran on the local computer, not that inference ran there. The model and reasoning tier shown are dispatch settings, not independent verification of the inference backend.

## 启动 · Quick start

需要 Python 3.9+ 和现代浏览器。解压后，在包含 `serve.py` 的目录运行对应命令。无需 API Key、数据库或额外 Python 包。  
From the extracted folder containing `serve.py`, run **one** of the following:

**macOS / Linux**
```sh
python3 serve.py
```

**Windows（PowerShell 或 CMD）**
```powershell
python serve.py
```
若系统仅有 Python Launcher，用 `py -3 serve.py`。 / If you use the Windows Python launcher, run `py -3 serve.py` instead.

打开终端打印的地址（默认 <http://127.0.0.1:56420/>）。保持终端运行；按 Ctrl+C 停止。在已占用端口上不要关闭其他服务，可给命令追加 `--port 56422`。  
Open the printed local address and leave the terminal running. Stop with Ctrl+C. If the port is in use, append `--port 56422`.

首次启动等待接入是正常的。点击「连接我的 Dot」，按 [CONNECT.md](CONNECT.md) 检查指令、授权自己的本机目录，再让 Dot 回传实际任务。无需每次刷新。  
An empty first launch is expected. Use **Connect my Dot** and follow [CONNECT.md](CONNECT.md). The dashboard updates as new snapshots arrive; it does not discover or dispatch agents itself.

## 读懂状态 · Reading the panel

- **本地 / 云端**指执行工具的位置。模型或推理档位未返回时，卡片显示「未确认」；英文显示 “Unknown”。不能从型号猜测执行位置。 / Missing metadata stays unknown.
- **绿色回传灯**表示最近一份状态已送达且本地事件流已连接，不代表与云端实时直连。 / The green light confirms local report delivery and a connected local event stream.
- **隐私边界**：仅监听本机回环地址，浏览器只读。不要上传 `status.json`、日志、密钥、私人提示或原始任务记录。 / Keep runtime files local. Review every screenshot before sharing.

## 验证范围 · Verification scope

V1 独立候选已在 macOS ARM64 上验证：13 项通过，1 项 Windows 专属测试跳过。Chrome 实测状态从空闲到执行再到完成，无需刷新。 / Standalone V1: 13 tests passed on native macOS ARM64, one Windows-only test skipped; Chrome verified idle → running → completed without manual refresh.

共享实现已在原生 Windows 上通过报告器和服务测试，并在 Chrome 中验证 V1 从等待到运行再到完成。截图来自 macOS；不代表 Windows 上的 Dot 客户端接入已验证。先前 Windows 记录针对共享源码，不是这个 V1 单独发布包的原生复测。  
The shared source passed Windows-native reporter/server tests and a V1 lifecycle check in Chrome. That evidence does not certify Windows Dot client integration or a Windows-native rerun of this standalone package.

本地运行测试 / Run the included tests: `python3 -m unittest -v` (Windows: `python -m unittest -v`).

[MIT License](LICENSE)
