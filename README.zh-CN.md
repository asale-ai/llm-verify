# llm-verify

**检测你正在用的 LLM 端点：模型真假、计费掺水、中转来源、性能与降智。**

[![crates.io](https://img.shields.io/crates/v/llm-verify.svg)](https://crates.io/crates/llm-verify)
[![Downloads](https://img.shields.io/crates/d/llm-verify.svg)](https://crates.io/crates/llm-verify)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](#许可)

[English](README.md) · **简体中文**

单二进制，无运行时依赖。给它一个 base URL、一个 key 和一个模型名，它从外部把这个端点探一遍，输出一份可以直接用浏览器打开的 HTML 报告。

## 目录

- [安装](#安装)
- [用法](#用法)
- [报告怎么读](#报告怎么读)
- [在 AI 编程工具里用](#在-ai-编程工具里用)
- [能测什么](#能测什么)
- [能力边界](#能力边界)
- [许可](#许可)

## 安装

有 Rust 工具链（1.82+）时，直接从 crates.io 装：

```bash
cargo install llm-verify
```

没有工具链就用安装脚本，它会下载预编译好的二进制：

```bash
curl -fsSL https://raw.githubusercontent.com/asale-ai/llm-verify/main/install.sh | sh
```

Windows 用 `irm https://raw.githubusercontent.com/asale-ai/llm-verify/main/install.ps1 | iex`。

## 用法

```bash
llm-verify --base-url https://api.anthropic.com \
           --api-key sk-ant-... \
           --model claude-opus-4-5
```

跑完会生成一份 HTML 报告并自动在浏览器打开。

凭据也可以放进 `.env` 或环境变量，这样命令行就只剩模型名：

```bash
# .env
LLM_VERIFY_BASE_URL=https://api.anthropic.com
LLM_VERIFY_API_KEY=sk-ant-...
LLM_VERIFY_MODEL=claude-opus-4-5
```

```bash
llm-verify
```

### 不花钱先看清整套探针

`probes` 会列出每一个步骤、它到底在问什么、属于哪一组。它不联网也不需要 key，
所以也是查 `--only` / `--skip` 可用 id 的地方：

```bash
llm-verify probes                              # 全部 29 个步骤、41 项结果
llm-verify probes --only identity,consistency  # 只看这两组
llm-verify probes --lang zh
```

![终端录像](.repolish/demo.svg)

### 运行示例

用默认的 `balanced` 深度经 OpenRouter 检测 `gpt-5.6-sol`——40 项探针，47 次请求，耗时 131.2s：

![探针执行过程](docs/ScreenShot_1.png)

跑完的汇总里有判定、两条轴和分组得分：

![判定汇总](docs/ScreenShot_2.png)

`Relayed` / `Relay`：模型是真的，中间过了一跳。拉低分数的是渠道溯源和性能，身份和计费都没问题。

同一个模型两次检测的完整 HTML 报告：

<img src=".repolish/tables/zh-cn/t-33c21b.svg" alt="运行示例" width="880">

<details>
<summary>运行示例（表格原文）</summary>

| 报告 | 真伪 | 来源 | 评分 |
|---|---|---|---|
| [openrouter.ai](docs/llm-verify-openrouter-ai-20260815-125833.html)（[在线预览](https://htmlpreview.github.io/?https://github.com/asale-ai/llm-verify/blob/main/docs/llm-verify-openrouter-ai-20260815-125833.html)） | 第三方转发 | 普通中转 | 92 / 100 |
| [gw.asale.ai](docs/llm-verify-gw-asale-ai-20260815-130656.html)（[在线预览](https://htmlpreview.github.io/?https://github.com/asale-ai/llm-verify/blob/main/docs/llm-verify-gw-asale-ai-20260815-130656.html)） | 第三方转发 | 无法确定 | 93 / 100 |

</details>

同样的模型、同样的判定，分数只差两分，报告读起来却不一样：OpenRouter 在响应头里留了自己的标记，来源能落到具体的一跳；后一条路径没有任何渠道特征，来源只能是「无法确定」，而不是「干净」。来源和评分、判定是三条独立的读数。

### 常用参数

<img src=".repolish/tables/zh-cn/t-71ac00.svg" alt="常用参数" width="880">

<details>
<summary>常用参数（表格原文）</summary>

| 参数 | 说明 |
|---|---|
| `--protocol anthropic\|openai` | 不填会根据 URL 与模型名自动推断 |
| `--depth fast\|balanced\|forensic` | 默认 `balanced`。`forensic` 采样更多、更慢更贵，但结论更硬 |
| `--turbo` | 还能给出结论的最快跑法：9 次请求而不是 21 次，且并发发出。代价是放弃佐证性的身份探针，以及用来识别「网页会话重建出来的端点」的那几项契约检查 |
| `--concurrency N` | 同时在途的请求数，默认 1。只在你确知对面能同时应答这么多时才调高 —— 延迟类探针任何时候都独占运行 |
| `--claimed-model <ID>` | 供应商宣称的模型名与实际请求的不同时用——查降级就靠它 |
| `--lang en\|zh` | 报告语言。默认跟随系统 locale，识别不出则用英文 |
| `-o <path>` | HTML 报告路径，传目录则自动命名 |
| `--json <path>` | 同时输出机器可读的 JSON |
| `--no-open` | 不自动打开浏览器 |

</details>

### 退出码

<img src=".repolish/tables/zh-cn/t-402e74.svg" alt="退出码" width="880">

<details>
<summary>退出码（表格原文）</summary>

| 码 | 含义 |
|---|---|
| 0 | 干净 |
| 1 | 评分不及格，或判定为存疑 / 假冒 / 无法判定 |
| 2 | 命中硬门禁 |

</details>

可以直接当 CI 门禁用。

### OpenJudge 的 Claude 真伪评分

[OpenJudge](https://github.com/agentscope-ai/OpenJudge) 的 `claude_authenticity` cookbook 用一次开启 thinking 的请求给 Claude 端点打百分制分数：九项加权检查，85 分及以上为「正版」，60 分及以上为「疑似」，再低为「可能伪造」。`llm-verify` 内置了它的移植版——同样的请求、同样的检查项、同样的权重——两边的分数可以直接对照。

它出现在两个地方。常规检测里，对宣称为 Claude、且走 Anthropic 协议的模型，会多发这一个请求（步骤 `claude_authenticity`），评分卡在终端摘要里占一行、在 HTML 报告里占一个面板。另外有一个只做这件事的子命令，同时接受 OpenJudge 的参数名和我们自己的：

```bash
llm-verify openjudge --base-url https://your-endpoint --api-key sk-... claude-opus-5-5 claude-sonnet-5
llm-verify claude-authenticity --endpoint https://your-endpoint/v1/messages --api_key sk-... --mode quick claude-opus-5-5
llm-verify openjudge --skip-identity --extract-prompt --json claude-opus-5-5
```

只有全部模型都判为「正版」时才以 0 退出。`--skip-identity` 跳过三项身份检查，用于端点自己注入了人设的情况；`--extract-prompt` 再花五个请求，尝试让模型复述被注入的系统提示词。

读这个分数时要知道两点：

- **评分卡原样按 OpenJudge 的算法给出**，包括它偏严的地方。Anthropic 的 effort 一代模型对 `thinking: {"type": "enabled"}` 默认只返回带签名、文本为空的 thinking 块，除非请求另带 `display: "summarized"`，而 OpenJudge 的请求不带——所以直连官方 API 同样会丢这 22 分。评分卡会标出这一点（`thinking_withheld`）；在完整检测里，如果只丢了这部分分数，该步骤不会算作端点的问题。
- **它是一项输入，不是结论。** 评分卡只看一次响应的形状。模型是不是卖的那个、计费是否诚实、链路上有什么，仍由其余探针回答。

## 报告怎么读

结论分两条**互相独立**的轴：

- **真伪**：正品 / 正品（有瑕疵）/ 第三方转发 / 存疑 / 假冒 / 无法判定
- **来源**：官方直连 / 云平台 / 订阅号 / 普通中转 / 逆向渠道 / 无法确定

一个经过中转的真模型，真伪是「第三方转发」而不是「假冒」——链路更长，但模型没被换。

**硬门禁**是加权分掩盖不掉的硬事实，命中任意一条直接判定存疑并以退出码 2 结束：

静默 fallback · 共享池裸转发 · 档位降级 · 第三方壳注入 · 缓存回放 · 隐藏 prompt 注入 · 响应重放

## 在 AI 编程工具里用

技能就在本仓库的 [`skills/llm-verify/SKILL.md`](skills/llm-verify/SKILL.md)，用 [`skills`](https://skills.sh) 安装即可，它支持 Claude Code、Codex、Cursor、OpenCode 等 70 多个 agent：

```bash
npx skills add asale-ai/llm-verify
```

```bash
npx skills add asale-ai/llm-verify -g              # 装到用户级，所有项目可用
npx skills add asale-ai/llm-verify -a claude-code  # 只装一个 agent
npx skills add asale-ai/llm-verify --list          # 先看看有什么再装
```

也发布在 [ClawHub](https://clawhub.ai)：

```bash
clawhub install @asale-ai/llm-verify
```

装好之后直接问「帮我看看这个 API 是不是真的」「这个中转站有没有多收钱」就会自动调用。

技能本身只是使用说明，实际检测由 `llm-verify` 二进制执行，所以两者都需要。

## 能测什么

41 项探针，分七组：

<img src=".repolish/tables/zh-cn/t-9472f3.svg" alt="能测什么" width="880">

<details>
<summary>能测什么（表格原文）</summary>

| 组 | 回答的问题 |
|---|---|
| 协议契约 | 这是不是一条正牌 API 通道 |
| 流式传输 | 流式响应是否规范，有没有空 body |
| 计量计费 | 计费数字可信吗，有没有多收钱 |
| 渠道溯源 | 这条链路上有哪些中转 |
| 性能速度 | 首字延迟、吞吐与抖动 |
| 模型身份 | 背后跑的是不是它声称的那个模型 |
| 跨请求一致性 | 多次请求的行为是否一致 |

</details>

## 能力边界

对诚实供应商的一次误判，代价远高于一次漏检。工具在证据不足时一律弃权，不猜结论。以下几条请一并了解：

- **只做到「档位」粒度**（旗舰 / 中档 / 轻量）。同档位内的相邻版本（如同系列的 4.5 与 4.6）无法区分。
- **档位判定依赖采样，样本少时会摆动。** 默认深度用 9 道能力题，相邻档位之间仍可能因单题得失差一档；工具在差距不明显时会主动弃权，代价是可能漏掉真实的降级。要拿得出手的结论请用 `--depth forensic`（15 道题）。报告里会写明这次判定用了多少道题、领先次优档位多少。
- **能力高于宣称不算欺诈**，只有实测低于宣称才计入风险。
- **中间层注入会污染身份指纹**，所以协议契约层先跑，发现注入时身份结论会自动降权。
- **无法证明服务端权重就是官方权重**，只能证明行为与预期一致或不一致。
- **一次检测只代表此刻**，渐进式降级需要定期重跑对比。

## 许可

[Apache-2.0](LICENSE)
