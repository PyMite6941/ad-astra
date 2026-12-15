//! The spec sheet: every part's worked-out sizes and every check, as Markdown.

use crate::parts::Base;
use std::fmt::Write as _;

pub fn spec_sheet(base: &Base) -> String {
    let mut s = String::from("# Moon base spec sheet\n\nMade by `cargo run -p astra-models`. Every number below is worked out from the design settings at the end.\n\n");
    let (name, what, _, _) = crate::SCENARIOS[base.design.scenario()];
    let _ = writeln!(s, "**Scenario:** {name} ({what}).\n");
    let checks = base.all_checks();
    let failed: Vec<_> = checks.iter().filter(|(_, c)| !c.ok).collect();
    let _ = writeln!(s, "**Checks:** {} of {} pass.\n", checks.len() - failed.len(), checks.len());
    for (part, c) in &failed {
        let _ = writeln!(s, "- FAIL, {part}: {} ({})", c.label, c.detail);
    }
    if !failed.is_empty() {
        s.push('\n');
    }
    for p in &base.parts {
        if p.specs.is_empty() && p.checks.is_empty() {
            continue;
        }
        let _ = writeln!(s, "## {}\n\n| Number | Value | How |\n|---|---|---|", p.name);
        for sp in &p.specs {
            let _ = writeln!(s, "| {} | {} {} | {} |", sp.label, fmt(sp.value), sp.unit, sp.how);
        }
        for c in &p.checks {
            let _ = writeln!(s, "| Check: {} | {} | {} |", c.label, if c.ok { "pass" } else { "FAIL" }, c.detail);
        }
        s.push('\n');
    }
    if !base.site_checks.is_empty() {
        let _ = writeln!(s, "## Site layout\n");
        for c in &base.site_checks {
            let _ = writeln!(s, "- {}: {} ({})", if c.ok { "pass" } else { "FAIL" }, c.label, c.detail);
        }
        s.push('\n');
    }
    let _ = writeln!(s, "## Design settings\n\n| Setting | Value |\n|---|---|");
    for (k, v) in base.design.values() {
        let _ = writeln!(s, "| `{k}` | {} |", fmt(v));
    }
    s
}

fn fmt(v: f64) -> String {
    if v.abs() >= 1000.0 { format!("{v:.0}") } else if v.abs() >= 10.0 { format!("{v:.1}") } else { format!("{v:.2}") }
}
