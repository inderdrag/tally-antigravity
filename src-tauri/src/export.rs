use crate::models::DetailedReport;

fn na(lang: &str) -> &'static str { if lang == "ru" { "н/д" } else { "n/a" } }
fn fmt_opt(v: Option<i64>, lang: &str) -> String { match v { Some(n) => fmt_int(n), None => na(lang).to_string() } }
fn fmt_int(n: i64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 && ch != '-' { out.push(','); }
        out.push(ch);
    }
    out.chars().rev().collect()
}
fn fmt_usd(v: f64) -> String { format!("${v:.4}") }
fn acc_label(acc: &str, lang: &str) -> &'static str {
    match (acc, lang) {
        ("exact", "ru") => "ТОЧНО", ("estimated", "ru") => "ОЦЕНКА (~)", ("mixed", "ru") => "СМЕШ.",
        ("exact", _) => "EXACT", ("estimated", _) => "EST ~", _ => "MIXED",
    }
}
fn adapter_name(id: &str) -> &str {
    match id { "claude_code" => "Claude Code", "codex" => "Codex", "opencode" => "OpenCode", "antigravity" => "Antigravity", "chatgpt" => "ChatGPT", other => other }
}

pub fn to_markdown(report: &DetailedReport, lang: &str) -> String {
    let ru = lang == "ru";
    let mut md = String::new();
    if ru {
        md.push_str("# Tally — Подробный отчёт по токенам и стоимости API\n\n");
        md.push_str(&format!("- Дата формирования: `{}`\n- Период: `{}` | Точность: `{}`\n\n", report.generated_at, report.range, report.accuracy_filter));
    } else {
        md.push_str("# Tally — Detailed Token & API Cost Report\n\n");
        md.push_str(&format!("- Generated at: `{}`\n- Range: `{}` | Accuracy filter: `{}`\n\n", report.generated_at, report.range, report.accuracy_filter));
    }
    for p in &report.projects {
        md.push_str(&format!("## {}\n\n", p.project_name));
        for t in &p.tasks {
            md.push_str(&format!("### {} ({} · {})\n\n", t.title, acc_label(&t.accuracy, lang), fmt_usd(t.cost_total_usd)));
            md.push_str(if ru {
                "| Время | Инструмент | Модель | Effort | Input | Cache Read | Cache Write | Reasoning | Output | Всего | API Cost | Точность |\n"
            } else {
                "| Time | Tool | Model | Effort | Input | Cache Read | Cache Write | Reasoning | Output | Total | API Cost | Accuracy |\n"
            });
            md.push_str("| :--- | :--- | :--- | :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :--- |\n");
            for s in &t.steps {
                let ts_short: String = s.timestamp.chars().take(19).collect();
                md.push_str(&format!(
                    "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
                    ts_short, adapter_name(&s.adapter), s.model_canonical, s.reasoning_effort.as_deref().unwrap_or(na(lang)),
                    fmt_int(s.input_uncached), fmt_opt(s.cached_read, lang), fmt_opt(s.cached_write, lang),
                    fmt_opt(s.reasoning_tokens, lang), fmt_int(s.output_tokens), fmt_int(s.total_tokens),
                    fmt_usd(s.cost_total_usd), acc_label(&s.accuracy, lang),
                ));
            }
            md.push_str("\n");
        }
    }
    md.push_str("---\n\n");
    let tt = &report.total_tokens;
    let tc = &report.total_cost;
    if ru {
        md.push_str(&format!("## ИТОГО\n\n### 1. ИТОГО по токенам\n\n**Общее число токенов:** `{}`\n\n", fmt_int(tt.grand_total)));
        md.push_str(&format!("- Input (без кэша): `{}`\n- Cache Read: `{}`\n- Cache Write: `{}`\n- Reasoning: `{}`\n- Output: `{}`\n\n**По инструментам:**\n",
            fmt_int(tt.input_uncached),
            if tt.cached_read_available { fmt_int(tt.cached_read) } else { na(lang).to_string() },
            if tt.cached_write_available { fmt_int(tt.cached_write) } else { na(lang).to_string() },
            if tt.reasoning_available { fmt_int(tt.reasoning_tokens) } else { na(lang).to_string() },
            fmt_int(tt.output_tokens)));
    } else {
        md.push_str(&format!("## SUMMARY / TOTALS\n\n### 1. TOTAL TOKENS\n\n**Grand total tokens:** `{}`\n\n", fmt_int(tt.grand_total)));
        md.push_str(&format!("- Input (uncached): `{}`\n- Cache Read: `{}`\n- Cache Write: `{}`\n- Reasoning: `{}`\n- Output: `{}`\n\n**By tool:**\n",
            fmt_int(tt.input_uncached),
            if tt.cached_read_available { fmt_int(tt.cached_read) } else { na(lang).to_string() },
            if tt.cached_write_available { fmt_int(tt.cached_write) } else { na(lang).to_string() },
            if tt.reasoning_available { fmt_int(tt.reasoning_tokens) } else { na(lang).to_string() },
            fmt_int(tt.output_tokens)));
    }
    for i in &tt.by_adapter { md.push_str(&format!("- {}: `{}` ({:.1}%)\n", i.label, fmt_int(i.tokens), i.share_pct)); }
    md.push_str(if ru { "\n**По моделям:**\n" } else { "\n**By model:**\n" });
    for i in &tt.by_model { md.push_str(&format!("- {}: `{}` ({:.1}%)\n", i.label, fmt_int(i.tokens), i.share_pct)); }
    md.push_str(if ru { "\n**По уровню рассуждения:**\n" } else { "\n**By reasoning effort:**\n" });
    for i in &tt.by_effort { md.push_str(&format!("- {}: `{}` ({:.1}%)\n", i.label, fmt_int(i.tokens), i.share_pct)); }
    if ru {
        md.push_str(&format!("\n### 2. ИТОГО по ценам API\n\n**Общий эквивалент API:** `{}`\n- По точным данным (`ТОЧНО`): `{}`\n- По оценкам (`ОЦЕНКА (~)`): `{}`\n- Экономия за счёт кэша: `-{}`\n",
            fmt_usd(tc.grand_total_usd), fmt_usd(tc.exact_usd), fmt_usd(tc.estimated_usd), fmt_usd(tc.cache_savings_usd)));
    } else {
        md.push_str(&format!("\n### 2. TOTAL API EQUIVALENT\n\n**Grand total API equivalent:** `{}`\n- Exact metered (`EXACT`): `{}`\n- Estimated (`EST ~`): `{}`\n- Cache savings: `-{}`\n",
            fmt_usd(tc.grand_total_usd), fmt_usd(tc.exact_usd), fmt_usd(tc.estimated_usd), fmt_usd(tc.cache_savings_usd)));
    }
    md
}

pub fn to_html(report: &DetailedReport, lang: &str) -> String {
    let ru = lang == "ru";
    let mut rows_html = String::new();
    for p in &report.projects {
        rows_html.push_str(&format!("<h2>{}</h2>", html_escape(&p.project_name)));
        for t in &p.tasks {
            rows_html.push_str(&format!("<div class=\"task\"><h3>{} <span class=\"badge {}\">{}</span> <span class=\"mono\">{}</span></h3><table><thead><tr><th>{}</th><th>{}</th><th>{}</th><th>Effort</th><th>Input</th><th>Cache R</th><th>Cache W</th><th>Reasoning</th><th>Output</th><th>{}</th><th>API Cost</th><th>{}</th></tr></thead><tbody>",
                html_escape(&t.title), if t.accuracy == "estimated" { "est" } else { "exact" }, acc_label(&t.accuracy, lang), fmt_usd(t.cost_total_usd),
                if ru { "Время" } else { "Time" }, if ru { "Инструмент" } else { "Tool" }, if ru { "Модель" } else { "Model" }, if ru { "Всего" } else { "Total" }, if ru { "Точность" } else { "Accuracy" }));
            for s in &t.steps {
                let ts_short: String = s.timestamp.chars().take(19).collect();
                rows_html.push_str(&format!("<tr><td class=\"mono\">{}</td><td>{}</td><td>{}</td><td class=\"mono\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td><span class=\"badge {}\">{}</span></td></tr>",
                    html_escape(&ts_short), html_escape(adapter_name(&s.adapter)), html_escape(&s.model_canonical), html_escape(s.reasoning_effort.as_deref().unwrap_or(na(lang))),
                    fmt_int(s.input_uncached), fmt_opt(s.cached_read, lang), fmt_opt(s.cached_write, lang), fmt_opt(s.reasoning_tokens, lang),
                    fmt_int(s.output_tokens), fmt_int(s.total_tokens), fmt_usd(s.cost_total_usd), if s.accuracy == "estimated" { "est" } else { "exact" }, acc_label(&s.accuracy, lang)));
            }
            rows_html.push_str("</tbody></table></div>");
        }
    }
    let tt = &report.total_tokens;
    let tc = &report.total_cost;
    format!(
        r#"<!doctype html><html lang="{lang}"><head><meta charset="utf-8"><title>Tally Report</title>
<style>body{{font-family:Inter,system-ui,sans-serif;background:#F6F5F0;color:#1C1D20;padding:32px}}.wrap{{max-width:1180px;margin:0 auto}}.task,.totals{{background:#fff;border:1px solid #E3E1DA;border-radius:16px;padding:16px;margin-bottom:14px}}table{{width:100%;border-collapse:collapse;font-size:12px}}th,td{{padding:7px 8px;border-bottom:1px solid #ECEAE2;text-align:left}}.num,.mono{{font-family:"IBM Plex Mono",monospace;font-variant-numeric:tabular-nums}}.num{{text-align:right}}.badge{{font-size:11px;padding:2px 8px;border-radius:999px;font-family:"IBM Plex Mono",monospace}}.badge.exact{{border:1px solid #C8C5BC}}.badge.est{{border:1px dashed #9A6318;color:#9A6318}}.band{{padding:16px 0}}.band+.band{{border-top:2px solid #1C1D20}}.hero{{font-family:"IBM Plex Mono",monospace;font-size:28px;font-weight:600}}</style></head>
<body><div class="wrap"><h1>Tally — {title}</h1>{rows_html}<section class="totals"><div class="band"><div>{b1}</div><div class="hero">{grand_tok} tokens</div></div><div class="band"><div>{b2}</div><div class="hero">{grand_usd} USD</div><div class="mono">Exact: {exact_usd} · Est: {est_usd} · Saved: -{save_usd}</div></div></section></div></body></html>"#,
        lang = lang, title = if ru { "Подробный отчёт" } else { "Detailed Report" }, rows_html = rows_html,
        b1 = if ru { "1. ИТОГО ПО ТОКЕНАМ" } else { "1. TOTAL TOKENS" }, grand_tok = fmt_int(tt.grand_total),
        b2 = if ru { "2. ИТОГО ПО ЦЕНАМ API" } else { "2. TOTAL API EQUIVALENT" }, grand_usd = fmt_usd(tc.grand_total_usd),
        exact_usd = fmt_usd(tc.exact_usd), est_usd = fmt_usd(tc.estimated_usd), save_usd = fmt_usd(tc.cache_savings_usd),
    )
}

pub fn to_json(report: &DetailedReport) -> String { serde_json::to_string_pretty(report).unwrap_or_else(|_| "{}".to_string()) }
fn html_escape(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }
