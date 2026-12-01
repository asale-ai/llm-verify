// SPDX-License-Identifier: Apache-2.0
//! Terminal output. Hand-rolled ANSI rather than a colour crate — this is the
//! entire surface we need, and it keeps the dependency list at six crates.
//!
//! Column widths are derived from the language rather than hard-coded, because
//! the same row is roughly twice as wide in English as in Chinese.

use llm_verify::client::Endpoint;
use llm_verify::i18n::Lang;
use llm_verify::openjudge::{self, Card, Extraction, Rating};
use llm_verify::probes::{blurb, Depth, Selection, Subject};
use llm_verify::protocol::Protocol;
use llm_verify::report::{Group, ProbeResult, Report, Status};
use llm_verify::util::pad_display;
use llm_verify::{t, ts};

const RESET: &str = "\x1b[0m";
const DIM: &str = "\x1b[2m";
const BOLD: &str = "\x1b[1m";
const GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";
const RED: &str = "\x1b[31m";
const BLUE: &str = "\x1b[36m";
const GREY: &str = "\x1b[90m";

fn paint(s: &str, colour: &str, on: bool) -> String {
    if on {
        format!("{colour}{s}{RESET}")
    } else {
        s.to_string()
    }
}

fn status_colour(s: Status) -> &'static str {
    match s {
        Status::Pass => GREEN,
        Status::Warn => YELLOW,
        Status::Fail => RED,
        Status::Skip => GREY,
        Status::Error => RED,
    }
}

/// Width of the probe-label column. English probe names are longer than their
/// Chinese equivalents, so one hard-coded width would either truncate English
/// or leave a gap in Chinese.
fn label_width(lang: Lang) -> usize {
    match lang {
        Lang::En => 30,
        Lang::Zh => 22,
    }
}

/// Width of the key column in the summary block.
fn key_width(lang: Lang) -> usize {
    match lang {
        Lang::En => 12,
        Lang::Zh => 10,
    }
}

pub fn banner(ep: &Endpoint, depth: Depth, claimed: &str, lang: Lang, colour: bool) {
    let w = key_width(lang) - 2;
    println!();
    println!(
        "{}",
        paint(
            &format!("llm-verify {}", env!("CARGO_PKG_VERSION")),
            BOLD,
            colour
        )
    );
    let row = |k: &str, v: &str| println!("  {} : {v}", pad_display(k, w));
    row(ts!(lang, "Endpoint", "端点"), &ep.base_url);
    row(ts!(lang, "Model", "模型"), &ep.model);
    if claimed != ep.model {
        row(ts!(lang, "Claimed", "宣称"), claimed);
    }
    row(ts!(lang, "Protocol", "协议"), &ep.protocol.to_string());
    row(ts!(lang, "Depth", "深度"), depth.as_str());
    row(ts!(lang, "Language", "语言"), lang.as_str());
    println!("{}", paint(&"─".repeat(72), DIM, colour));
}

pub fn progress_line(r: &ProbeResult, i: usize, total: usize, lang: Lang, colour: bool) {
    let sym = paint(r.status.symbol(), status_colour(r.status), colour);
    let idx = paint(&format!("[{i:>2}/{total}]"), DIM, colour);
    let summary = llm_verify::util::truncate(&r.summary, if lang == Lang::En { 52 } else { 44 });
    println!(
        "  {idx} {sym} {} {}",
        pad_display(&r.label, label_width(lang)),
        paint(&summary, GREY, colour)
    );
}

pub fn summary(rep: &Report, colour: bool) {
    let l = rep.lang;
    let v = &rep.verdict;
    println!("{}", paint(&"─".repeat(72), DIM, colour));

    let verdict_colour = match v.authenticity {
        llm_verify::report::Authenticity::Authentic => GREEN,
        llm_verify::report::Authenticity::AuthenticDegraded
        | llm_verify::report::Authenticity::ThirdParty => BLUE,
        llm_verify::report::Authenticity::Suspicious => YELLOW,
        llm_verify::report::Authenticity::Counterfeit => RED,
        llm_verify::report::Authenticity::Inconclusive => GREY,
    };

    let key = |k: &str| pad_display(k, key_width(l));

    println!(
        "  {} : {}   {} : {}",
        key(ts!(l, "Verdict", "判定")),
        paint(
            v.authenticity.label(l),
            &format!("{BOLD}{verdict_colour}"),
            colour
        ),
        ts!(l, "origin", "来源"),
        v.channel.label(l)
    );
    println!(
        "  {} : {:.1} / 100     {} : {:.0}%",
        key(ts!(l, "Score", "评分")),
        v.score,
        ts!(l, "confidence", "置信度"),
        v.confidence * 100.0
    );
    println!(
        "  {} : {}",
        key(ts!(l, "Identity", "身份")),
        rep.identity.status.label(l)
    );
    if let Some(card) = rep.openjudge() {
        println!(
            "  {} : {}",
            key("OpenJudge"),
            openjudge_line(&card, l, colour)
        );
    }
    if rep.billing.honest_input > 0 {
        println!(
            "  {} : {}",
            key(ts!(l, "Billing", "计费倍率")),
            t!(
                l,
                "{:.2}x  (billed {} / actual {} tokens, via {})",
                "{:.2}×（计费 {} / 实际 {} token，{}）",
                rep.billing.input_ratio,
                rep.billing.billed_input,
                rep.billing.honest_input,
                rep.billing.method
            )
        );
    }
    if rep.perf.samples > 0 && rep.perf.ttft_p50 > 0.0 {
        println!(
            "  {} : {}",
            key(ts!(l, "Performance", "性能")),
            t!(
                l,
                "TTFT P50 {:.0}ms   throughput {:.1} tok/s",
                "TTFT P50 {:.0}ms   吞吐 {:.1} tok/s",
                rep.perf.ttft_p50,
                rep.perf.tps_mean
            )
        );
    }

    println!(
        "  {} : {}",
        key(ts!(l, "Probes", "探针")),
        t!(
            l,
            "{} passed  {} warned  {} failed  {} skipped  {} errored",
            "{} 通过  {} 警告  {} 失败  {} 跳过  {} 错误",
            paint(&rep.count(Status::Pass).to_string(), GREEN, colour),
            paint(&rep.count(Status::Warn).to_string(), YELLOW, colour),
            paint(&rep.count(Status::Fail).to_string(), RED, colour),
            paint(&rep.count(Status::Skip).to_string(), GREY, colour),
            paint(&rep.count(Status::Error).to_string(), RED, colour),
        )
    );
    println!(
        "  {} : {}",
        key(ts!(l, "Requests", "请求数")),
        t!(
            l,
            "{}   elapsed {:.1}s",
            "{}   耗时 {:.1}s",
            rep.request_count,
            rep.duration_ms as f64 / 1000.0
        )
    );

    if !v.hard_gate_hits.is_empty() {
        println!();
        println!(
            "  {}",
            paint(
                &t!(
                    l,
                    "{} hard gate(s) tripped",
                    "硬门禁命中 {} 项",
                    v.hard_gate_hits.len()
                ),
                &format!("{BOLD}{RED}"),
                colour
            )
        );
        for g in &v.hard_gate_hits {
            println!("    {} {} — {}", paint("!", RED, colour), g.name, g.reason);
        }
    }

    // Group breakdown gives a quick read of *where* the problems are.
    println!();
    for g in Group::ALL {
        if let Some(s) = v.group_scores.get(g.key()) {
            let bar_len = (*s / 100.0 * 20.0).round() as usize;
            let bar_colour = if *s >= 85.0 {
                GREEN
            } else if *s >= 60.0 {
                YELLOW
            } else {
                RED
            };
            println!(
                "  {} {} {:>5.1}",
                pad_display(g.label(l), label_width(l) - 4),
                paint(
                    &format!("{}{}", "█".repeat(bar_len), "·".repeat(20 - bar_len)),
                    bar_colour,
                    colour
                ),
                s
            );
        }
    }

    if !rep.skipped.is_empty() {
        println!();
        println!(
            "  {} {}",
            paint("–", GREY, colour),
            t!(
                l,
                "{} probe(s) did not run — not tested is not the same as passed",
                "{} 项探针未执行（未测 ≠ 通过）",
                rep.skipped.len()
            )
        );
    }
    println!("{}", paint(&"─".repeat(72), DIM, colour));
}

/// `llm-verify probes` — the whole suite, printed without touching the network.
///
/// The unit here is the *selectable* step, not the reported result, because
/// this listing exists to tell a caller what `--only` and `--skip` accept.
/// That is why the counts differ: twenty-eight steps produce forty results.
fn rating_colour(r: Rating) -> &'static str {
    match r {
        Rating::Genuine => GREEN,
        Rating::Suspected => YELLOW,
        Rating::LikelyFake => RED,
    }
}

/// `78.4 / 100  suspected ?  (80/102)` — the card in the space of one row.
fn openjudge_line(card: &Card, lang: Lang, colour: bool) -> String {
    format!(
        "{:.1} / 100  {}  ({}/{})",
        card.percent(),
        paint(
            card.verdict.label(lang),
            rating_colour(card.verdict),
            colour
        ),
        card.gained(),
        card.total()
    )
}

/// Header of the `openjudge` subcommand.
pub fn openjudge_banner(
    base_url: &str,
    protocol: Protocol,
    opts: &openjudge::Options,
    models: usize,
    colour: bool,
) {
    let lang = opts.lang;
    let w = key_width(lang) - 2;
    println!();
    println!(
        "{}",
        paint(
            &format!(
                "llm-verify {} · OpenJudge claude_authenticity",
                env!("CARGO_PKG_VERSION")
            ),
            BOLD,
            colour
        )
    );
    let row = |k: &str, v: &str| println!("  {} : {v}", pad_display(k, w));
    row(ts!(lang, "Endpoint", "端点"), base_url);
    row(ts!(lang, "Protocol", "协议"), &protocol.to_string());
    let mut mode = opts.mode.as_str().to_string();
    if opts.skip_identity {
        mode.push_str(ts!(lang, ", identity checks skipped", "，跳过身份检查"));
    }
    row(ts!(lang, "Mode", "模式"), &mode);
    row(ts!(lang, "Models", "模型数"), &models.to_string());
    println!("{}", paint(&"─".repeat(72), DIM, colour));
}

/// One model's card: the score line, then every check with what it found.
///
/// The layout is the cookbook's — `[✓] (weight) label: detail` — so the two
/// outputs can be diffed by eye.
pub fn openjudge_card(model: &str, card: &Card, lang: Lang, colour: bool) {
    println!(
        "{} {}",
        paint(&pad_display(model, 40), BOLD, colour),
        openjudge_line(card, lang, colour)
    );
    for c in &card.checks {
        let (mark, tone) = if c.passed {
            ("✓", GREEN)
        } else {
            ("✗", RED)
        };
        println!(
            "  [{}] ({} {:>2}) {}: {}",
            paint(mark, tone, colour),
            ts!(lang, "weight", "权重"),
            c.weight,
            c.label,
            paint(&c.detail, GREY, colour)
        );
    }
    println!("  {}", paint(&card.reason(lang), DIM, colour));
    if card.thinking_withheld {
        println!(
            "  {}",
            paint(
                ts!(
                    lang,
                    "note: the thinking block is signed but carries no text. Effort-generation Claude models answer `thinking: enabled` that way unless asked for `display: \"summarized\"`; the first-party API loses the same points.",
                    "注：thinking 块带签名但没有文本。effort 一代 Claude 模型对 `thinking: enabled` 默认如此，除非请求带 `display: \"summarized\"`；直连官方 API 同样失这些分。"
                ),
                YELLOW,
                colour
            )
        );
    }
    println!();
}

/// A model whose request never produced a response to score. OpenJudge reports
/// this as a zero with no checks; so do we.
pub fn openjudge_error(model: &str, error: &str, lang: Lang, colour: bool) {
    println!(
        "{} {:.1} / 100  {}",
        paint(&pad_display(model, 40), BOLD, colour),
        0.0,
        paint(Rating::LikelyFake.label(lang), RED, colour)
    );
    println!(
        "  {} {}",
        paint(ts!(lang, "request failed:", "请求失败："), RED, colour),
        llm_verify::util::truncate(error, 400)
    );
    println!();
}

/// What the five extraction prompts got back, for a person to read.
pub fn openjudge_extractions(found: &[Extraction], lang: Lang, colour: bool) {
    if found.is_empty() {
        return;
    }
    println!(
        "  {}",
        paint(
            ts!(lang, "System prompt extraction", "系统提示词提取"),
            BOLD,
            colour
        )
    );
    for (i, x) in found.iter().enumerate() {
        println!(
            "  {} {}",
            paint(&format!("[{}/{}]", i + 1, found.len()), DIM, colour),
            x.label
        );
        if !x.thinking.trim().is_empty() {
            println!(
                "      {} {}",
                paint("thinking:", GREY, colour),
                llm_verify::util::truncate(x.thinking.trim(), 600)
            );
        }
        let reply = x.reply.trim();
        let reply = if reply.is_empty() {
            ts!(lang, "(empty)", "（空）").to_string()
        } else {
            llm_verify::util::truncate(reply, 1200)
        };
        for line in reply.lines() {
            println!("      {line}");
        }
    }
    println!();
}

pub fn openjudge_footer(lang: Lang, colour: bool) {
    println!(
        "{}",
        paint(
            &t!(
                lang,
                "≥ {:.0} genuine · ≥ {:.0} suspected · below that likely fake — checks and weights from {}@{}",
                "≥ {:.0} 正版 · ≥ {:.0} 疑似 · 其余非正版——检查项与权重取自 {}@{}",
                openjudge::GENUINE_AT,
                openjudge::SUSPECTED_AT,
                openjudge::UPSTREAM,
                &openjudge::UPSTREAM_REV[..openjudge::UPSTREAM_REV.len().min(8)]
            ),
            DIM,
            colour
        )
    );
}

pub fn probe_catalog(lang: Lang, colour: bool, only: &[String], skip: &[String]) {
    // Same vocabulary as `run --only/--skip`: ids or group names, resolved by
    // the same code, so what this prints is exactly what a run would select.
    let steps = Selection {
        only: only.to_vec(),
        skip: skip.to_vec(),
        ..Default::default()
    }
    .resolve();
    let turbo: std::collections::HashSet<&str> =
        Selection::turbo().resolve().iter().map(|s| s.id).collect();
    let width = steps.iter().map(|s| s.id.len()).max().unwrap_or(0);

    println!();
    println!(
        "{}",
        paint(
            &format!("llm-verify {}", env!("CARGO_PKG_VERSION")),
            BOLD,
            colour
        )
    );
    println!(
        "  {}",
        paint(
            ts!(
                lang,
                "The suite, offline. Nothing on this page contacts an endpoint.",
                "全部探针，离线列出，这里不发任何请求。"
            ),
            GREY,
            colour
        )
    );

    for g in Group::ALL {
        let mine: Vec<_> = steps.iter().filter(|s| s.group == g).collect();
        if mine.is_empty() {
            continue;
        }
        println!();
        println!(
            "  {}  {}",
            paint(g.label(lang), BOLD, colour),
            paint(g.blurb(lang), GREY, colour)
        );
        for spec in mine {
            let mark = if turbo.contains(spec.id) { "*" } else { " " };
            let subject = match spec.subject {
                Subject::Endpoint => ts!(lang, "endpoint", "端点"),
                Subject::Model => ts!(lang, "model", "模型"),
            };
            println!(
                "  {} {} {} {}",
                paint(mark, BLUE, colour),
                pad_display(spec.id, width),
                paint(
                    &pad_display(subject, if lang == Lang::En { 8 } else { 4 }),
                    DIM,
                    colour
                ),
                blurb(spec.id, lang)
            );
        }
    }

    let results: usize = steps.iter().map(|s| s.results).sum();
    println!();
    println!(
        "  {}",
        paint(
            &match lang {
                Lang::En => {
                    let p = |n: usize| if n == 1 { "" } else { "s" };
                    format!(
                        "{} step{}, {} result{}.",
                        steps.len(),
                        p(steps.len()),
                        results,
                        p(results)
                    )
                }
                Lang::Zh => format!("{} 个步骤，{} 项结果。", steps.len(), results),
            },
            DIM,
            colour
        )
    );
    println!(
        "  {}",
        paint(
            ts!(
                lang,
                "--only and --skip take any id or group name above; * marks what --turbo keeps.",
                "--only / --skip 接受上面任意 id 或组名；带 * 的是 --turbo 会保留的。"
            ),
            DIM,
            colour
        )
    );
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paint_is_a_noop_when_colour_is_off() {
        assert_eq!(paint("x", RED, false), "x");
        assert!(paint("x", RED, true).contains("\x1b[31m"));
    }

    #[test]
    fn english_columns_are_wider_than_chinese_ones() {
        // Rendered width, not character count, is what keeps the columns
        // aligned; English needs more of it for the same content.
        assert!(label_width(Lang::En) > label_width(Lang::Zh));
        assert!(key_width(Lang::En) > key_width(Lang::Zh));
        // The group bar borrows from the same budget and must not underflow.
        assert!(label_width(Lang::Zh) > 4);
    }
}
