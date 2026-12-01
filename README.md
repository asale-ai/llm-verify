<img src=".repolish/hero.svg" alt="" width="100%">

# llm-verify

**Verify the LLM endpoint you are actually using: model authenticity, billing inflation, relay provenance, performance and silent downgrades.**

[![crates.io](https://img.shields.io/crates/v/llm-verify.svg)](https://crates.io/crates/llm-verify)
[![Downloads](https://img.shields.io/crates/d/llm-verify.svg)](https://crates.io/crates/llm-verify)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](#licence)
[![repolish](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/asale-ai/llm-verify/main/.repolish/badge.json)](https://github.com/asale-ai/repolish)

<img src=".repolish/overview.svg" alt="llm-verify at a glance" width="880">


**English** · [简体中文](README.zh-CN.md)

A single binary with no runtime dependencies. You point it at a base URL, a key and a model name; it probes the endpoint from the outside and writes an HTML report you open in a browser.

## Contents

- [Install](#install)
- [Use](#use)
- [Reading the report](#reading-the-report)
- [Use it from an AI coding tool](#use-it-from-an-ai-coding-tool)
- [What it checks](#what-it-checks)
- [Use it as a library](#use-it-as-a-library)
- [Limits](#limits)
- [Licence](#licence)

## Install

From crates.io, with a Rust toolchain (1.82+):

```bash
cargo install llm-verify
```

Without a toolchain, the install script fetches a prebuilt binary:

```bash
curl -fsSL https://raw.githubusercontent.com/asale-ai/llm-verify/main/install.sh | sh
```

On Windows: `irm https://raw.githubusercontent.com/asale-ai/llm-verify/main/install.ps1 | iex`

## Use

```bash
llm-verify --base-url https://api.anthropic.com \
           --api-key sk-ant-... \
           --model claude-opus-4-5
```

It writes an HTML report and opens it.

Credentials can live in `.env` or the environment instead, leaving only the model on the command line:

```bash
# .env
LLM_VERIFY_BASE_URL=https://api.anthropic.com
LLM_VERIFY_API_KEY=sk-ant-...
LLM_VERIFY_MODEL=claude-opus-4-5
```

```bash
llm-verify
```

### See the suite without spending anything

`probes` prints every step, what it asks, and which group it belongs to. It
contacts nothing and needs no key, so it is also the way to find the ids that
`--only` and `--skip` accept:

```bash
llm-verify probes                              # all 29 steps, 41 results
llm-verify probes --only identity,consistency  # just those groups
llm-verify probes --lang zh
```

![terminal recording](.repolish/demo.svg)

### Example run

Probing `gpt-5.6-sol` through OpenRouter at the default `balanced` depth — 40 probes, 47 requests, 131.2s:

![Probe run](docs/ScreenShot_1.png)

The summary that follows carries the verdict, the two axes, and the per-group scores:

![Verdict summary](docs/ScreenShot_2.png)

`Relayed` / `Relay`: a real model, reached through one hop. Channel provenance and performance are what drag the groups down, not identity or billing.

Full HTML reports from two runs against the same model:

<img src=".repolish/tables/example-run.svg" alt="Example run" width="880">

<details>
<summary>Example run as a table</summary>

| Report | Verdict | Origin | Score |
|---|---|---|---|
| [openrouter.ai](docs/llm-verify-openrouter-ai-20260815-125833.html) ([preview](https://htmlpreview.github.io/?https://github.com/asale-ai/llm-verify/blob/main/docs/llm-verify-openrouter-ai-20260815-125833.html)) | Relayed | Relay | 92 / 100 |
| [gw.asale.ai](docs/llm-verify-gw-asale-ai-20260815-130656.html) ([preview](https://htmlpreview.github.io/?https://github.com/asale-ai/llm-verify/blob/main/docs/llm-verify-gw-asale-ai-20260815-130656.html)) | Relayed | Undetermined | 93 / 100 |

</details>

Same model, same verdict, two points apart — and the reports still differ. OpenRouter names itself in the response headers, so the origin is pinned to a single relay hop; the second path carries no channel markers at all, which leaves the origin *undetermined* rather than proven clean. Origin is a separate reading from both score and verdict.

### Options

<img src=".repolish/tables/options.svg" alt="Options" width="880">

<details>
<summary>Options as a table</summary>

| Flag | Meaning |
|---|---|
| `--protocol anthropic\|openai` | Inferred from the URL and model name if omitted |
| `--depth fast\|balanced\|forensic` | Default `balanced`. `forensic` samples more — slower and costlier, but firmer |
| `--turbo` | The quickest run that still reaches a verdict: 9 requests instead of 21, several at a time. Gives up the corroborating identity probes and the contract checks that catch a reconstructed endpoint |
| `--concurrency N` | Requests to keep in flight. Default 1. Only raise it against an endpoint you know answers that many at once — latency probes always run alone |
| `--claimed-model <ID>` | Use when the vendor's advertised name differs from the ID you request. This is how you check for a downgrade |
| `--lang en\|zh` | Report language. Follows the system locale, then falls back to English |
| `-o <path>` | HTML report path; pass a directory to auto-name the file |
| `--json <path>` | Also emit machine-readable JSON |
| `--no-open` | Do not open a browser |

</details>

### Exit codes

<img src=".repolish/tables/exit-codes.svg" alt="Exit codes" width="880">

<details>
<summary>Exit codes as a table</summary>

| Code | Meaning |
|---|---|
| 0 | Clean |
| 1 | Failing score, or a suspicious / counterfeit / inconclusive verdict |
| 2 | A hard gate tripped |

</details>

Usable as a CI gate as-is.

### OpenJudge's Claude authenticity card

[OpenJudge](https://github.com/agentscope-ai/OpenJudge)'s `claude_authenticity` cookbook scores a Claude endpoint out of 100 from one request with thinking on: nine weighted checks, 85 and up is *genuine*, 60 and up *suspected*, below that *likely fake*. `llm-verify` carries a port of it — the same request, the same checks, the same weights — so a number from here and a number from there can be laid side by side.

It shows up in two places. A normal run against a model claimed to be Claude, over Anthropic's protocol, sends that one request as the `claude_authenticity` step and prints the card as its own line in the summary and its own panel in the HTML report. And there is a command that does only this, under OpenJudge's flag names as well as ours:

```bash
llm-verify openjudge --base-url https://your-endpoint --api-key sk-... claude-opus-5-5 claude-sonnet-5
llm-verify claude-authenticity --endpoint https://your-endpoint/v1/messages --api_key sk-... --mode quick claude-opus-5-5
llm-verify openjudge --skip-identity --extract-prompt --json claude-opus-5-5
```

It exits 0 only when every model scores *genuine*. `--skip-identity` leaves out the three identity checks for an endpoint that injects a persona of its own; `--extract-prompt` spends five more requests trying to get such a persona recited.

Two things to know when reading the score:

- **The card is reported exactly as OpenJudge computes it**, including where it is harsh. Anthropic's effort-generation models answer `thinking: {"type": "enabled"}` with a signed block and no text unless the request also says `display: "summarized"`, which OpenJudge's does not — so the first-party API itself loses those 22 points. The card says so (`thinking_withheld`), and inside a full run the step is not held against the endpoint when that is the only thing it lost.
- **It is one input, not the verdict.** The card checks the shape of one response. Whether the model is the one sold, whether the billing is honest and what sits on the path are still answered by the rest of the run.

## Reading the report

The verdict has two **independent** axes:

- **Authenticity** — genuine / genuine-with-defects / relayed / suspicious / counterfeit / inconclusive
- **Origin** — direct from vendor / cloud platform / subscription-derived / relay / reconstructed channel / undetermined

A real model behind a relay is *relayed*, not *counterfeit*. Longer path, same model.

**Hard gates** are facts no weighted score can excuse. Any one of them forces a suspicious verdict and exit code 2:

silent fallback · shared-pool forwarding · tier downgrade · third-party wrapper injection · cache replay · hidden prompt injection · response replay

## Use it from an AI coding tool

The skill lives in this repository at [`skills/llm-verify/SKILL.md`](skills/llm-verify/SKILL.md). Install it with [`skills`](https://skills.sh), which supports Claude Code, Codex, Cursor, OpenCode and 70-odd other agents:

```bash
npx skills add asale-ai/llm-verify
```

```bash
npx skills add asale-ai/llm-verify -g              # user-level, every project
npx skills add asale-ai/llm-verify -a claude-code  # one agent only
npx skills add asale-ai/llm-verify --list          # look before installing
```

It is also published on [ClawHub](https://clawhub.ai):

```bash
clawhub install @asale-ai/llm-verify
```

Then just ask: *"is this API actually giving me what I paid for?"*

The skill is only the usage guide — the `llm-verify` binary does the work, so you need both.

## What it checks

41 probes across seven groups:

<img src=".repolish/tables/what-it-checks.svg" alt="What it checks" width="880">

<details>
<summary>What it checks as a table</summary>

| Group | Question it answers |
|---|---|
| Protocol contract | Is this a genuine API channel? |
| Streaming | Does streaming follow the protocol, or arrive empty? |
| Metering & billing | Are the token counts honest, or are you overcharged? |
| Channel provenance | What relays sit on this path? |
| Performance | First-token latency, throughput and jitter |
| Model identity | Is the model behind this the one that was sold? |
| Cross-request consistency | Does the endpoint behave the same way every time? |

</details>

## Use it as a library

The binary is a thin CLI over the crate, so an embedder gets the same probes, the same order and the same verdict — which is what lets it claim its own results and the published tool agree.

```toml
[dependencies]
llm-verify = { version = "0.4", default-features = false }
```

`default-features = false` drops the CLI half: clap, the terminal writer and the HTML renderer are dead weight in a service.

```rust
use llm_verify::{engine, probes::Cancel, Endpoint};

let cfg = engine::RunConfig::new(Endpoint {
    base_url: "https://api.anthropic.com".into(),
    api_key: std::env::var("ANTHROPIC_API_KEY")?,
    model: "claude-opus-4-5".into(),
    ..Default::default()
});
let report = engine::run(cfg, &Cancel::new(), &mut |_| {}).await?;
println!("{:?} {}", report.verdict.authenticity, report.verdict.score);
```

### Probing through a relay

Half the suite asks about *the endpoint* — its error envelopes, its response headers, the token counts it reports. Behind a relay those describe the relay, not the model, and several of them deliberately send malformed or unauthenticated requests, which is not traffic you want attributed to somebody else's account.

`Selection::model_only()` keeps only the steps whose evidence is the generated text itself, which survives any number of hops:

```rust
let cfg = engine::RunConfig::new(endpoint)
    .model_only()
    .depth(llm_verify::Depth::Fast)
    // Chosen by the caller and recorded in the report, so a contested verdict
    // can be replayed probe for probe.
    .seed(0x5EED)
    // Spread the run out instead of issuing it as one recognisable burst.
    .pace(Duration::from_secs(20), Duration::from_secs(180));
```

### When somebody is waiting for the answer

`Selection::turbo()` is `model_only` cut down to the probes a conclusion actually rests on, run several at a time:

```rust
let cfg = engine::RunConfig::new(endpoint).turbo(3);
```

The argument is how many requests the endpoint will answer at once — a statement about the far end, not about this crate. Set it too high and the run measures the endpoint's saturation instead of its behaviour, and on anything with a per-account concurrency budget it spends that budget on being examined. When in doubt, three.

Two things make overlapping safe rather than merely fast. Steps that measure a clock run alone, so a latency figure is never taken while this run has three other requests in the air. And each step draws its random payloads from its own generator, seeded from the run's seed and the step's id, so the same seed reproduces the same questions whatever order the scheduler happened to run them in.

What turbo gives up is documented probe by probe on `Selection::turbo`. The short version: the corroborating and merely descriptive identity probes, the dated-trivia knowledge check, and the three contract checks that catch an endpoint reconstructed from a web session. Put the last group back if you have not otherwise established what is on the far end:

```rust
Selection::turbo().plus(["max_tokens_truncation", "stop_sequence", "system_adherence"])
```

### Progress, cancellation, and your own probes

`engine::run` reports each step as it starts and finishes, and takes a `Cancel` that is honoured between steps. `Selection::with` appends your own [`Probe`] implementations, which share the run's client, seed and observation buffers — so a private probe is indistinguishable from a built-in one both in the report and on the wire. That matters if you are policing a marketplace: everything in this repository is readable by the endpoint you are probing.

To put your own graded questions in place of the published battery — worth doing for exactly that reason — use `replacing`, which drops the built-in step and lets your probe answer to its id:

```rust
Selection::turbo().replacing("capability", Arc::new(my_bank))
```

Not `minus(["capability"]).with(bank)`. `skip` applies to caller-supplied probes too, deliberately, so that spelling removes both and reports nothing: the run comes back with every other probe passing and the questions never asked.

### What it costs

Measured, not estimated — `tests/request_budget.rs` pins these so that adding a probe cannot quietly multiply anyone's bill:

<img src=".repolish/tables/what-it-costs.svg" alt="What it costs" width="880">

<details>
<summary>What it costs as a table</summary>

| Selection | Depth | Requests |
|---|---|---|
| `turbo` | `fast` | 9 |
| `model_only` | `fast` | 21 |
| `model_only` | `forensic` | 46 |
| everything | `balanced` | 49 |

</details>

One more for a model claimed to be Claude over Anthropic's protocol: the OpenJudge card, a single request. It is in neither `turbo` nor `model_only`.

The card is also there on its own — `llm_verify::openjudge::check(&client, &opts)` sends the request and scores it, `evaluate` scores a response you already hold. The library leaves `serde_json`'s `preserve_order` to its host rather than switching it on for every crate in the build; only the CLI enables it.

## Limits

One false accusation against an honest provider costs far more than one miss. This tool abstains when the evidence is thin rather than guessing. Please know the following:

- **Resolution stops at tier granularity** (flagship / mid / light). Adjacent versions inside one tier — say 4.5 and 4.6 of the same line — cannot be separated.
- **The tier call depends on sampling.** The default depth asks 9 capability questions, and adjacent tiers can still swing on a single one. The tool abstains when the margin is narrow, which costs it some genuine downgrades. Use `--depth forensic` (15 questions) when the answer has to hold up. The report states how many questions the call rests on and by how much the winner beat the runner-up.
- **Delivering above the claimed tier is not fraud** and carries no risk weight. Only measuring *below* the claim counts.
- **Middle layers contaminate identity fingerprints**, which is why the contract layer runs first; where injection is found, identity confidence is reduced automatically.
- **Server-side weights cannot be proven** — only whether behaviour matches expectations.
- **One run describes one moment.** Gradual degradation needs periodic re-runs and comparison.
- **The probes are public.** That is the point of an auditable tool, and it is a ceiling: an endpoint can read this repository too, and answer these questions honestly while serving everything else from somewhere cheaper. Timing can be disguised (`RunConfig::pace`); the questions cannot be. Anyone using this to police supply they do not control needs probes of their own on top — see `Selection::with` — and should treat the result as a probability rather than a proof.

## Licence

[Apache-2.0](LICENSE)

## Polished with repolish

<img src=".repolish/card.svg" alt="repolish report card" width="880">

This card is generated by [repolish](https://github.com/asale-ai/repolish) and is a plain file in this repository — no external fonts, no scripts, nothing hosted by a third party. To score your own: `npx @asale/repolish`.

