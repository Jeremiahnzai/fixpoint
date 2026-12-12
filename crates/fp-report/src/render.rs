//! HTML, Markdown and plain-text renderers for the document blocks.

use crate::doc::Block;

const CSS: &str = "\
:root{--bg:#fbfcfd;--fg:#16191d;--muted:#545b66;--line:#d9dde3;--head:#eef1f4}\
@media (prefers-color-scheme:dark){:root{--bg:#16191d;--fg:#eceef1;--muted:#a7adb6;--line:#3a3f47;--head:#22262c}}\
body{margin:0;background:var(--bg);color:var(--fg);font:14px/1.5 'Segoe UI Variable','Segoe UI',system-ui,-apple-system,sans-serif}\
main{max-width:960px;margin:0 auto;padding:24px 16px}\
h1{font-size:24px;margin:0 0 12px}h2{font-size:18px;margin:28px 0 8px}h3{font-size:15px;margin:20px 0 4px}\
dl{display:grid;grid-template-columns:max-content 1fr;gap:4px 16px;margin:8px 0}dt{color:var(--muted)}dd{margin:0}\
table{border-collapse:collapse;width:100%;margin:8px 0;font-size:13px;font-variant-numeric:tabular-nums}\
th,td{border:1px solid var(--line);padding:4px 8px;text-align:left;vertical-align:top}th{background:var(--head);font-weight:600}\
p{margin:6px 0}ul{margin:6px 0;padding-left:20px}\
@media print{body{background:#fff;color:#000}}";

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// A static page: inline styles, no scripts, no external resources.
pub(crate) fn html(blocks: &[Block]) -> String {
    let mut o = String::from(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>FixPoint report</title>\n<style>",
    );
    o.push_str(CSS);
    o.push_str("</style>\n</head>\n<body>\n<main>\n");
    for b in blocks {
        match b {
            Block::Heading(level, text) => o.push_str(&format!("<h{level}>{}</h{level}>\n", esc(text))),
            Block::Para(text) => o.push_str(&format!("<p>{}</p>\n", esc(text))),
            Block::Facts(facts) => {
                o.push_str("<dl>\n");
                for (k, v) in facts {
                    o.push_str(&format!("<dt>{}</dt><dd>{}</dd>\n", esc(k), esc(v)));
                }
                o.push_str("</dl>\n");
            }
            Block::List(items) => {
                o.push_str("<ul>\n");
                for i in items {
                    o.push_str(&format!("<li>{}</li>\n", esc(i)));
                }
                o.push_str("</ul>\n");
            }
            Block::Table { headers, rows } => {
                o.push_str("<table>\n<thead><tr>");
                for h in headers {
                    o.push_str(&format!("<th scope=\"col\">{}</th>", esc(h)));
                }
                o.push_str("</tr></thead>\n<tbody>\n");
                for row in rows {
                    o.push_str("<tr>");
                    for c in row {
                        o.push_str(&format!("<td>{}</td>", esc(c)));
                    }
                    o.push_str("</tr>\n");
                }
                o.push_str("</tbody>\n</table>\n");
            }
        }
    }
    o.push_str("</main>\n</body>\n</html>\n");
    o
}

/// Escapes characters Markdown would interpret, and keeps table cells on one line.
fn md(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|' => {
                out.push('\\');
                out.push(c);
            }
            '\n' | '\r' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

pub(crate) fn markdown(blocks: &[Block]) -> String {
    let mut o = String::new();
    for b in blocks {
        match b {
            Block::Heading(level, text) => o.push_str(&format!("{} {}\n\n", "#".repeat(usize::from(*level)), md(text))),
            Block::Para(text) => o.push_str(&format!("{}\n\n", md(text))),
            Block::Facts(facts) => {
                for (k, v) in facts {
                    o.push_str(&format!("- **{}:** {}\n", md(k), md(v)));
                }
                o.push('\n');
            }
            Block::List(items) => {
                for i in items {
                    o.push_str(&format!("- {}\n", md(i)));
                }
                o.push('\n');
            }
            Block::Table { headers, rows } => {
                let line = |cells: Vec<String>| format!("| {} |\n", cells.join(" | "));
                o.push_str(&line(headers.iter().map(|h| md(h)).collect()));
                o.push_str(&line(headers.iter().map(|_| "---".to_owned()).collect()));
                for row in rows {
                    o.push_str(&line(row.iter().map(|c| md(c)).collect()));
                }
                o.push('\n');
            }
        }
    }
    o
}

pub(crate) fn text(blocks: &[Block]) -> String {
    let mut o = String::new();
    for b in blocks {
        match b {
            Block::Heading(level, t) => {
                let rule = match level {
                    1 => '=',
                    2 => '-',
                    _ => '·',
                };
                if *level <= 2 {
                    o.push_str(&format!("{t}\n{}\n\n", rule.to_string().repeat(t.chars().count())));
                } else {
                    o.push_str(&format!("{t}\n"));
                }
            }
            Block::Para(t) => o.push_str(&format!("{t}\n\n")),
            Block::Facts(facts) => {
                let width = facts.iter().map(|(k, _)| k.chars().count()).max().unwrap_or(0);
                for (k, v) in facts {
                    o.push_str(&format!("{k:<width$}  {v}\n"));
                }
                o.push('\n');
            }
            Block::List(items) => {
                for i in items {
                    o.push_str(&format!("  • {i}\n"));
                }
                o.push('\n');
            }
            Block::Table { headers, rows } => {
                for row in rows {
                    let cells: Vec<String> = headers
                        .iter()
                        .zip(row)
                        .enumerate()
                        .map(|(i, (h, c))| if i == 0 { c.clone() } else { format!("{h}: {c}") })
                        .collect();
                    o.push_str(&format!("  • {}\n", cells.join(" · ")));
                }
                o.push('\n');
            }
        }
    }
    o
}
