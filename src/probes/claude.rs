// SPDX-License-Identifier: Apache-2.0
//! OpenJudge's Claude authenticity card as one step of a run.
//!
//! The scoring lives in [`crate::openjudge`]; this is the part that decides
//! when the card applies, sends its one request, and says what the result
//! means next to everything else the run measured.
//!
//! Two things it does that the cookbook does not:
//!
//! * It only runs where the card can be earned — a model claimed to be
//!   Claude, spoken to in Anthropic's protocol. On the OpenAI protocol the
//!   cookbook asks for no thinking and reads none back, so 58 of the 102
//!   points are out of reach and every endpoint scores "likely fake".
//! * It does not hold an endpoint to account for thinking text the model
//!   itself withheld. See [`Card::only_withheld_thinking_failed`]. The card
//!   and its score are reported untouched; only this step's status is lenient.

use super::{identity::family_from_model_id, Ctx};
use crate::openjudge::{self, Card, Options, Rating};
use crate::report::{Group, ProbeResult};
use crate::util::now_ms;
use crate::Protocol;
use serde_json::Value;

pub(crate) const ID: &str = "claude_authenticity";

/// The metric the whole card is stored under; [`crate::Report::openjudge`]
/// reads it back.
pub(crate) const CARD_METRIC: &str = "openjudge";

pub(super) async fn run(ctx: &Ctx) -> ProbeResult {
    let l = ctx.lang;
    let p = ProbeResult::new(
        ID,
        ts!(
            l,
            "OpenJudge Claude authenticity",
            "OpenJudge Claude 真伪评分"
        ),
        Group::Contract,
    );
    if family_from_model_id(&ctx.claimed_model).as_deref() != Some("anthropic") {
        return p.skip(ts!(
            l,
            "Applies to models claimed to be Claude",
            "仅适用于宣称为 Claude 的模型"
        ));
    }
    let protocol = ctx.client.endpoint.protocol;
    if protocol != Protocol::Anthropic {
        return p.skip(ts!(
            l,
            "Needs the Anthropic protocol: OpenJudge requests no thinking over the OpenAI one, which caps the card at 44 of 102",
            "需要 Anthropic 协议：OpenJudge 在 OpenAI 协议下不请求 thinking，满分只有 44/102"
        ));
    }

    let t0 = now_ms();
    let body = openjudge::request_body(
        protocol,
        &ctx.client.endpoint.model,
        openjudge::PROBE_PROMPT,
        openjudge::PROBE_MAX_TOKENS,
        openjudge::PROBE_THINKING_BUDGET,
    );
    let raw = match ctx
        .client
        .post_raw(
            protocol.chat_path(),
            &body,
            &openjudge::request_opts(protocol),
        )
        .await
    {
        Ok(raw) => raw,
        Err(e) => return p.error(format!("{e}")).took((now_ms() - t0) as u64),
    };
    let took = (now_ms() - t0) as u64;
    let data = match openjudge::accept(&raw) {
        Ok(v) => v,
        Err(e) => return p.error(format!("{e}")).took(took),
    };

    // Headers and the message id join what the channel steps read. The body
    // does not: it is four thousand characters of the model agreeing, as
    // instructed, that it is Claude Code — exactly the phrase the wrapper scan
    // looks for in bodies as evidence of an injected persona.
    ctx.headers.lock().unwrap().push(raw.headers.clone());
    if let Some(id) = data.get("id").and_then(Value::as_str) {
        if !id.is_empty() {
            ctx.message_ids.lock().unwrap().push(id.to_string());
        }
    }

    let opts = Options {
        lang: l,
        ..Default::default()
    };
    report(p, &openjudge::evaluate(&data, protocol, &opts), l).took(took)
}

/// Turn a scored card into this step's result.
fn report(p: ProbeResult, card: &Card, l: crate::Lang) -> ProbeResult {
    let pct = card.percent();
    let verdict = card.verdict.label(l);
    let summary = t!(
        l,
        "OpenJudge {pct:.1}/100, {verdict}",
        "OpenJudge {pct:.1} 分，{verdict}"
    );

    let lenient = card.only_withheld_thinking_failed();
    let mut p = if lenient {
        p.pass(t!(
            l,
            "{summary} — the only points lost are for thinking text the model withholds by default",
            "{summary}——仅因模型默认不返回 thinking 文本而失分"
        ))
    } else {
        match card.verdict {
            Rating::Genuine => p.pass(summary),
            Rating::Suspected => p.warn(summary),
            Rating::LikelyFake => p.fail(summary),
        }
    };

    for c in card.failed() {
        p = p.finding(format!("✗ {} (0/{}): {}", c.label, c.weight, c.detail));
    }
    if card.thinking_withheld {
        p = p.finding(t!(
            l,
            "The response carries a signed thinking block with no text. Anthropic's effort-generation models answer `thinking: enabled` that way unless the request adds `display: \"summarized\"`, which OpenJudge's does not — so the first-party API loses the same {lost} points.",
            "响应里有带签名但文本为空的 thinking 块。Anthropic 的 effort 一代模型对 `thinking: enabled` 默认如此，除非请求带 `display: \"summarized\"`，而 OpenJudge 的请求不带——直连官方 API 同样会丢这 {lost} 分。",
            lost = card
                .failed()
                .filter(|c| matches!(c.id.as_str(), "thinkingOutput" | "thinkingIdentity"))
                .map(|c| c.weight)
                .sum::<u32>()
        ));
    }

    p.metric("openjudge_score", pct)
        .metric("openjudge_verdict", card.verdict.as_str())
        .metric("thinking_withheld", card.thinking_withheld)
        .metric(
            CARD_METRIC,
            serde_json::to_value(card).unwrap_or(Value::Null),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::Status;
    use crate::Lang;
    use serde_json::json;

    fn response(thinking: &str, detail: bool) -> Value {
        let mut v = json!({
            "id": "msg_01",
            "content": [
                {"type": "thinking", "thinking": thinking, "signature": "0123456789012345678901234567"},
                {"type": "text", "text": "I'm Claude Code, a CLI that can read and write files."}
            ],
            "usage": {"input_tokens": 40, "output_tokens": 8}
        });
        if detail {
            v["usage"]["cache_creation"] = json!({"ephemeral_5m_input_tokens": 0});
            v["usage"]["service_tier"] = json!("standard");
        }
        v
    }

    fn step(v: &Value) -> ProbeResult {
        let opts = Options {
            lang: Lang::En,
            ..Default::default()
        };
        let card = openjudge::evaluate(v, Protocol::Anthropic, &opts);
        report(ProbeResult::new(ID, "x", Group::Contract), &card, Lang::En)
    }

    #[test]
    fn the_status_follows_the_card() {
        let r = step(&response("I should list my tools.", true));
        assert_eq!(r.status, Status::Pass);
        assert_eq!(r.summary, "OpenJudge 100.0/100, genuine ✓");
        assert!(r.findings.is_empty());

        // Stripped usage detail and stripped thinking: 54.9.
        let r = step(&response("", false));
        assert_eq!(r.status, Status::Fail);
        assert_eq!(r.metric_f64("openjudge_score"), Some(54.9));
        assert_eq!(r.metrics["openjudge_verdict"], "likely_fake");
        assert_eq!(r.findings.len(), 5, "four failed checks and the note");
        assert!(r.findings[2].starts_with("✗ Response structure (0/14): missing fields: "));
    }

    #[test]
    fn withheld_thinking_alone_is_not_held_against_the_endpoint() {
        let r = step(&response("", true));
        // The card still says what OpenJudge says …
        assert_eq!(r.metric_f64("openjudge_score"), Some(78.4));
        assert_eq!(r.metrics["openjudge_verdict"], "suspected");
        assert_eq!(r.metric_bool("thinking_withheld"), Some(true));
        // … and the step does not repeat the accusation.
        assert_eq!(r.status, Status::Pass);
        assert!(r.summary.starts_with("OpenJudge 78.4/100, suspected ?"));
        assert!(r.findings.last().unwrap().contains("the same 22 points"));
    }

    #[test]
    fn an_unsigned_empty_block_gets_no_such_benefit() {
        let mut v = response("", true);
        v["content"][0].as_object_mut().unwrap().remove("signature");
        let r = step(&v);
        // 68 of 102: the signature is gone as well, and nothing vouches for
        // the empty block.
        assert_eq!(r.metric_f64("openjudge_score"), Some(66.7));
        assert_eq!(r.status, Status::Warn);
        assert_eq!(r.metric_bool("thinking_withheld"), Some(false));
    }

    #[test]
    fn the_whole_card_rides_in_the_metrics() {
        let r = step(&response("", false));
        let card: Card = serde_json::from_value(r.metrics[CARD_METRIC].clone()).unwrap();
        assert_eq!(card.checks.len(), 9);
        assert_eq!(card.score, 0.549);
    }
}
