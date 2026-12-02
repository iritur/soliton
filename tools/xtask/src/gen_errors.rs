// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Single-source `SolError` catalogue code generator (ADR-026).
//!
//! Parses `kernel/abi/errors.toml` with `toml_lite` (zero external crates) and
//! generates `kernel/abi/src/error_gen.rs` containing the closed domain constants
//! and typed `SolError` constants with doc comments and detail contracts.

use crate::toml_lite::{self, Doc};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

pub const INPUT_REL: &str = "kernel/abi/errors.toml";
pub const OUTPUT_REL: &str = "kernel/abi/src/error_gen.rs";

/// Closed ADR-026 domain set: kernel-only `INTERNAL = 0` plus six wire domains `1..=6`.
const CLOSED_DOMAINS: &[(&str, u8, &str)] = &[
    (
        "internal",
        0,
        "Kernel-only internal error domain; never valid on the wire.",
    ),
    (
        "authority",
        1,
        "Capability missing, revoked, or lacking a required method right.",
    ),
    (
        "admission",
        2,
        "Well-formed request refused by reservation or policy contract.",
    ),
    ("resource", 3, "Quota, memory, or ring capacity exhausted."),
    (
        "peer",
        4,
        "Peer endpoint closed, restarted, or protocol-incompatible.",
    ),
    (
        "argument",
        5,
        "Malformed field, unrecognized opcode, or invalid alignment.",
    ),
    (
        "device",
        6,
        "Hardware fault, DMA/IOMMU refusal, or device timeout.",
    ),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorEntry {
    pub domain_name: String,
    pub domain_id: u8,
    pub code: u16,
    pub name: String,
    pub doc: String,
    pub detail: String,
}

fn is_snake_case(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_lowercase() || bytes[bytes.len() - 1] == b'_' {
        return false;
    }
    let mut prev_underscore = false;
    for &b in bytes {
        match b {
            b'a'..=b'z' | b'0'..=b'9' => prev_underscore = false,
            b'_' if !prev_underscore => prev_underscore = true,
            _ => return false,
        }
    }
    true
}

fn validate_single_line(field: &str, section: &str, value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(format!("[{section}]: `{field}` must not be empty"));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(format!(
            "[{section}]: `{field}` must be a single line without control characters"
        ));
    }
    Ok(trimmed.to_string())
}

pub fn parse_catalogue(raw: &str) -> Result<Vec<ErrorEntry>, String> {
    let doc: Doc = toml_lite::parse(raw)?;
    if doc.get("").is_some_and(|t| !t.is_empty()) {
        return Err("unexpected top-level key outside any [section]".into());
    }

    let domains = doc
        .get("domains")
        .ok_or_else(|| "missing [domains] section".to_string())?;
    if domains.len() != CLOSED_DOMAINS.len() {
        return Err(format!(
            "[domains]: expected exact closed set of {} domains, found {}",
            CLOSED_DOMAINS.len(),
            domains.len()
        ));
    }
    for &(name, expected_id, _) in CLOSED_DOMAINS {
        let got = domains
            .get(name)
            .and_then(|v| v.as_int())
            .ok_or_else(|| format!("[domains]: missing integer domain `{name}`"))?;
        if got != i64::from(expected_id) {
            return Err(format!(
                "[domains]: `{name}` must be {expected_id} (ADR-026 closed domain), got {got}"
            ));
        }
    }

    let mut entries = Vec::new();
    let mut seen_codes: BTreeSet<(u8, u16)> = BTreeSet::new();
    let mut seen_consts: BTreeSet<String> = BTreeSet::new();

    for (section, table) in &doc {
        if section.is_empty() || section == "domains" {
            continue;
        }
        let Some((dom, name)) = section.split_once('.') else {
            return Err(format!(
                "section [{section}]: expected [<domain>.<snake_case_name>]"
            ));
        };
        if name.contains('.') {
            return Err(format!(
                "section [{section}]: nested sub-sections beyond <domain>.<name> are not allowed"
            ));
        }
        let Some(&(_, domain_id, _)) = CLOSED_DOMAINS.iter().find(|&&(d, _, _)| d == dom) else {
            return Err(format!(
                "section [{section}]: unknown domain `{dom}` (closed set is internal + 6 wire domains)"
            ));
        };
        if !is_snake_case(name) {
            return Err(format!(
                "section [{section}]: error name `{name}` must be ASCII snake_case"
            ));
        }

        for key in table.keys() {
            if !matches!(key.as_str(), "code" | "doc" | "detail") {
                return Err(format!("[{section}]: unknown key `{key}`"));
            }
        }

        let code_i64 = table
            .get("code")
            .and_then(|v| v.as_int())
            .ok_or_else(|| format!("[{section}]: missing integer `code`"))?;
        if !(1..=i64::from(u16::MAX)).contains(&code_i64) {
            return Err(format!(
                "[{section}]: `code` must be nonzero u16 (1..=65535), got {code_i64}"
            ));
        }
        let code = code_i64 as u16;
        if !seen_codes.insert((domain_id, code)) {
            return Err(format!(
                "[{section}]: duplicate numeric code {code} in domain `{dom}`"
            ));
        }

        let const_name = format!("{}_{}", dom.to_ascii_uppercase(), name.to_ascii_uppercase());
        if !seen_consts.insert(const_name.clone()) {
            return Err(format!(
                "[{section}]: duplicate generated constant `{const_name}`"
            ));
        }

        let doc_raw = table
            .get("doc")
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("[{section}]: missing string `doc`"))?;
        let doc_str = validate_single_line("doc", section, doc_raw)?;

        let detail_raw = table
            .get("detail")
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("[{section}]: missing string `detail` contract sentence"))?;
        let detail_str = validate_single_line("detail", section, detail_raw)?;

        entries.push(ErrorEntry {
            domain_name: dom.to_string(),
            domain_id,
            code,
            name: name.to_string(),
            doc: doc_str,
            detail: detail_str,
        });
    }

    if entries.is_empty() {
        return Err("catalogue defines zero error codes".into());
    }

    entries.sort_by_key(|e| (e.domain_id, e.code));
    Ok(entries)
}

pub fn render_rust(entries: &[ErrorEntry]) -> String {
    let mut out = String::with_capacity(4096);
    out.push_str("// SPDX-License-Identifier: Apache-2.0 OR MIT\n");
    out.push_str("// @generated by `cargo xtask gen-errors` from `kernel/abi/errors.toml`.\n");
    out.push_str(
        "// Do not edit by hand; update `kernel/abi/errors.toml` and run `cargo xtask gen-errors`.\n\n",
    );
    out.push_str("use crate::error::SolError;\n\n");

    for &(dom, id, doc) in CLOSED_DOMAINS {
        let upper = dom.to_ascii_uppercase();
        let _ = writeln!(out, "/// {doc}");
        let _ = writeln!(out, "pub const DOMAIN_{upper}: u8 = {id};");
    }

    out.push('\n');
    out.push_str("const _: () = assert!(DOMAIN_INTERNAL == crate::error::INTERNAL);\n");
    out.push_str("const _: () = assert!(DOMAIN_DEVICE == crate::error::MAX_WIRE_DOMAIN);\n");

    for entry in entries {
        out.push('\n');
        let dom_upper = entry.domain_name.to_ascii_uppercase();
        let const_name = format!("{dom_upper}_{}", entry.name.to_ascii_uppercase());
        let _ = writeln!(out, "/// {}", entry.doc);
        let _ = writeln!(out, "/// Detail: {}", entry.detail);
        let single = format!(
            "pub const {const_name}: SolError = SolError::new(DOMAIN_{dom_upper}, {}, 0);",
            entry.code
        );
        if single.len() <= 100 {
            let _ = writeln!(out, "{single}");
        } else {
            let _ = writeln!(
                out,
                "pub const {const_name}: SolError =\n    SolError::new(DOMAIN_{dom_upper}, {}, 0);",
                entry.code
            );
        }
    }

    out
}

pub fn generate_from_str(raw: &str) -> Result<(Vec<ErrorEntry>, String), String> {
    let entries = parse_catalogue(raw)?;
    let rendered = render_rust(&entries);
    Ok((entries, rendered))
}

pub fn diff_summary(actual: &str, expected: &str) -> String {
    let act_lines: Vec<&str> = actual.lines().collect();
    let exp_lines: Vec<&str> = expected.lines().collect();
    let max_len = act_lines.len().max(exp_lines.len());

    let mut diffs = 0usize;
    let mut preview = String::new();
    for idx in 0..max_len {
        let a = act_lines.get(idx).copied();
        let e = exp_lines.get(idx).copied();
        if a != e {
            diffs += 1;
            if diffs <= 8 {
                let lineno = idx + 1;
                if let Some(line) = a {
                    let _ = writeln!(preview, "  -{lineno}: {line}");
                }
                if let Some(line) = e {
                    let _ = writeln!(preview, "  +{lineno}: {line}");
                }
            }
        }
    }
    if diffs == 0 && actual != expected {
        diffs = 1;
        preview.push_str("  (line endings or trailing newline differ)\n");
    }
    let extra = if diffs > 8 {
        format!("  ... ({} more differing line(s))\n", diffs - 8)
    } else {
        String::new()
    };
    format!(
        "lines actual={} expected={}, differing={diffs}:\n{preview}{extra}",
        act_lines.len(),
        exp_lines.len()
    )
}

pub fn write(repo_root: &Path) -> Result<(), String> {
    let in_path = repo_root.join(INPUT_REL);
    let out_path = repo_root.join(OUTPUT_REL);
    let raw =
        fs::read_to_string(&in_path).map_err(|e| format!("read {}: {e}", in_path.display()))?;
    let (entries, rendered) = generate_from_str(&raw)?;
    fs::write(&out_path, &rendered).map_err(|e| format!("write {}: {e}", out_path.display()))?;
    println!(
        "gen-errors: wrote {OUTPUT_REL} ({} domains, {} codes)",
        CLOSED_DOMAINS.len(),
        entries.len()
    );
    Ok(())
}

pub fn check(repo_root: &Path) -> Result<(), String> {
    let in_path = repo_root.join(INPUT_REL);
    let out_path = repo_root.join(OUTPUT_REL);
    let raw =
        fs::read_to_string(&in_path).map_err(|e| format!("read {}: {e}", in_path.display()))?;
    let (entries, expected) = generate_from_str(&raw)?;
    let actual = fs::read_to_string(&out_path).map_err(|e| {
        format!(
            "read {}: {e} (run `cargo xtask gen-errors` to generate it)",
            out_path.display()
        )
    })?;
    if actual != expected {
        return Err(format!(
            "{OUTPUT_REL} is out of date with {INPUT_REL}:\n{}Run `cargo xtask gen-errors` to regenerate.",
            diff_summary(&actual, &expected)
        ));
    }
    println!(
        "gen-errors: OK ({} domains, {} codes; {OUTPUT_REL} up to date)",
        CLOSED_DOMAINS.len(),
        entries.len()
    );
    Ok(())
}

pub fn run(repo_root: &Path, args: &[String]) -> Result<(), String> {
    match args {
        [] => write(repo_root),
        [flag] if flag == "--check" => check(repo_root),
        _ => Err("usage: cargo xtask gen-errors [--check]".into()),
    }
}

pub fn run_selftest(repo_root: &Path) -> Result<(), String> {
    check(repo_root)?;
    let zero_code = "[domains]\ninternal = 0\nauthority = 1\nadmission = 2\nresource = 3\npeer = 4\nargument = 5\ndevice = 6\n[resource.bad]\ncode = 0\ndoc = \"x\"\ndetail = \"y\"\n";
    if parse_catalogue(zero_code).is_ok() {
        return Err("gen-errors selftest: code=0 fixture must fail".into());
    }
    let dup_code = "[domains]\ninternal = 0\nauthority = 1\nadmission = 2\nresource = 3\npeer = 4\nargument = 5\ndevice = 6\n[resource.a]\ncode = 1\ndoc = \"a\"\ndetail = \"d\"\n[resource.b]\ncode = 1\ndoc = \"b\"\ndetail = \"d\"\n";
    if parse_catalogue(dup_code).is_ok() {
        return Err("gen-errors selftest: duplicate code fixture must fail".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOMAINS_HEADER: &str = "\
[domains]
internal = 0
authority = 1
admission = 2
resource = 3
peer = 4
argument = 5
device = 6
";

    #[test]
    fn committed_error_gen_is_drift_free() {
        let root = crate::repo_root();
        check(&root).expect("kernel/abi/src/error_gen.rs drifted from kernel/abi/errors.toml");
    }

    #[test]
    fn rejects_zero_code() {
        let src = format!(
            "{DOMAINS_HEADER}\n[resource.zero]\ncode = 0\ndoc = \"zero\"\ndetail = \"none\"\n"
        );
        let err = parse_catalogue(&src).unwrap_err();
        assert!(err.contains("nonzero u16"), "unexpected error: {err}");
    }

    #[test]
    fn rejects_duplicate_code_in_domain() {
        let src = format!(
            "{DOMAINS_HEADER}\n[peer.a]\ncode = 2\ndoc = \"a\"\ndetail = \"d\"\n[peer.b]\ncode = 2\ndoc = \"b\"\ndetail = \"d\"\n"
        );
        let err = parse_catalogue(&src).unwrap_err();
        assert!(
            err.contains("duplicate numeric code"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn rejects_extra_or_wrong_domain() {
        let extra = format!(
            "{DOMAINS_HEADER}custom = 7\n[resource.a]\ncode = 1\ndoc = \"a\"\ndetail = \"d\"\n"
        );
        assert!(parse_catalogue(&extra).is_err());

        let wrong_id = DOMAINS_HEADER.replace("device = 6", "device = 9");
        let wrong_src = format!("{wrong_id}\n[device.a]\ncode = 1\ndoc = \"a\"\ndetail = \"d\"\n");
        let err = parse_catalogue(&wrong_src).unwrap_err();
        assert!(err.contains("must be 6"), "unexpected error: {err}");
    }

    #[test]
    fn rejects_non_snake_case_name_and_missing_detail() {
        let camel = format!(
            "{DOMAINS_HEADER}\n[argument.BadField]\ncode = 1\ndoc = \"a\"\ndetail = \"d\"\n"
        );
        let err = parse_catalogue(&camel).unwrap_err();
        assert!(err.contains("snake_case"), "unexpected error: {err}");

        let no_detail = format!("{DOMAINS_HEADER}\n[argument.bad_field]\ncode = 1\ndoc = \"a\"\n");
        let err = parse_catalogue(&no_detail).unwrap_err();
        assert!(err.contains("detail"), "unexpected error: {err}");
    }

    #[test]
    fn diff_summary_reports_changed_lines() {
        let summary = diff_summary("line1\nold\nline3\n", "line1\nnew\nline3\n");
        assert!(summary.contains("differing=1"), "summary: {summary}");
        assert!(summary.contains("-2: old"), "summary: {summary}");
        assert!(summary.contains("+2: new"), "summary: {summary}");
    }

    #[test]
    fn check_fails_with_diff_summary_when_drifted() {
        let tmp =
            std::env::temp_dir().join(format!("soliton-gen-errors-drift-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("kernel/abi/src")).unwrap();
        let toml = format!(
            "{DOMAINS_HEADER}\n[resource.quota_exhausted]\ncode = 1\ndoc = \"Quota reached.\"\ndetail = \"Limit hit.\"\n"
        );
        fs::write(tmp.join(INPUT_REL), &toml).unwrap();
        fs::write(tmp.join(OUTPUT_REL), "// stale generated output\n").unwrap();

        let err = check(&tmp).unwrap_err();
        let _ = fs::remove_dir_all(&tmp);
        assert!(err.contains("out of date"), "unexpected err: {err}");
        assert!(err.contains("differing="), "missing diff summary: {err}");
        assert!(
            err.contains("cargo xtask gen-errors"),
            "missing regen hint: {err}"
        );
    }
}
