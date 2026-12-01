//! Parse-speed comparison of KDL, TOML and JSON configuration documents.
//!
//! Soliton dossier study 16 — the measurement instrument. The same data is
//! generated in the three formats at three sizes and parsed into a generic
//! tree and into typed structs through serde. Timings are wall-clock per call,
//! median over an adaptive number of iterations, with `black_box` on inputs
//! and outputs. Each measurement is repeated and the round with the best
//! median is reported, to limit the noise of a shared virtual machine.
//!
//! See the study: docs/research/16-config-language.md
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::fmt::Write as _;
use std::hint::black_box;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

const ENDPOINT_NAMES: [&str; 6] = ["block", "net", "display", "input", "console", "rng"];
const ISOLATION: [&str; 4] = ["isolated", "fused", "sandboxed", "frame"];

/// The data in the shape TOML and JSON share.
#[derive(Deserialize, Serialize)]
struct Manifest {
    repo: String,
    component: Vec<Component>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
struct Component {
    name: String,
    version: String,
    isolation: String,
    enabled: bool,
    endpoints: Vec<String>,
    bind: Bind,
    restart: Restart,
    quota: Quota,
}

#[derive(Deserialize, Serialize)]
struct Bind {
    vendor: u32,
    class: u32,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
struct Restart {
    policy: String,
    backoff_ms: u32,
    max_restarts: u32,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
struct Quota {
    memory_bytes: u64,
    threads: u32,
}

/// kdl-rs yields a single node with a repeated name as its plain value and
/// only collects a sequence from the second occurrence, so a `Vec` field needs
/// to accept either shape.
mod one_or_many {
    use serde::{Deserialize, Deserializer};

    pub fn deserialize<'de, D, T>(d: D) -> Result<Vec<T>, D::Error>
    where
        D: Deserializer<'de>,
        T: Deserialize<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum OneOrMany<T> {
            One(T),
            Many(Vec<T>),
        }
        match OneOrMany::<T>::deserialize(d)? {
            OneOrMany::One(t) => Ok(vec![t]),
            OneOrMany::Many(v) => Ok(v),
        }
    }
}

/// The same data through `kdl`'s serde mapping. Empirical rules of kdl-rs 6.7
/// (checked by the probes in `src/bin/`): a document deserializes as a map
/// keyed by top-level node names; a node's properties and children merge into
/// one map under plain names (the `#@prop` spelling applies only when a node
/// mixes positional arguments with properties); there are no bare boolean
/// keywords, so booleans are flag child nodes; and a single occurrence of a
/// repeated node is not a sequence.
#[derive(Deserialize, Serialize)]
struct KdlManifest {
    repo: String,
    #[serde(deserialize_with = "one_or_many::deserialize")]
    component: Vec<KdlComponent>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
struct KdlComponent {
    name: String,
    version: String,
    isolation: String,
    #[serde(default)]
    enabled: bool,
    endpoints: Vec<String>,
    bind: Bind,
    restart: Restart,
    quota: Quota,
}

fn data(n: usize) -> Manifest {
    let component = (0..n)
        .map(|i| Component {
            name: format!("component-{i:05}"),
            version: format!("{}.{}.{}", i % 7, i % 13, i % 3),
            isolation: ISOLATION[i % ISOLATION.len()].to_owned(),
            enabled: i % 5 != 0,
            endpoints: ENDPOINT_NAMES.iter().map(|s| (*s).to_owned()).collect(),
            bind: Bind {
                vendor: 0x1af4,
                class: 0xff000 + (i as u32),
            },
            restart: Restart {
                policy: "on-fault".to_owned(),
                backoff_ms: 10,
                max_restarts: 5,
            },
            quota: Quota {
                memory_bytes: 67_108_864,
                threads: 8,
            },
        })
        .collect();
    Manifest {
        repo: "https://packages.example.invalid/site".to_owned(),
        component,
    }
}

fn kdl_text(m: &Manifest) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "repo \"{}\"", m.repo);
    for c in &m.component {
        let _ = writeln!(
            s,
            "component name=\"{}\" version=\"{}\" isolation=\"{}\" {{",
            c.name, c.version, c.isolation
        );
        let _ = writeln!(
            s,
            "    endpoints {}",
            c.endpoints
                .iter()
                .map(|e| format!("\"{e}\""))
                .collect::<Vec<_>>()
                .join(" ")
        );
        let _ = writeln!(
            s,
            "    bind vendor={} class={}",
            c.bind.vendor, c.bind.class
        );
        let _ = writeln!(
            s,
            "    restart policy=\"{}\" backoff-ms={} max-restarts={}",
            c.restart.policy, c.restart.backoff_ms, c.restart.max_restarts
        );
        let _ = writeln!(
            s,
            "    quota memory-bytes={} threads={}",
            c.quota.memory_bytes, c.quota.threads
        );
        if c.enabled {
            let _ = writeln!(s, "    enabled");
        }
        let _ = writeln!(s, "}}");
    }
    s
}

#[derive(Clone, Copy)]
struct Stats {
    median: Duration,
    p10: Duration,
    p90: Duration,
    iterations: usize,
}

fn measure(mut f: impl FnMut()) -> Stats {
    let start = Instant::now();
    f();
    let first = start.elapsed().as_secs_f64().max(1e-9);
    let iterations = (0.4 / first).clamp(5.0, 200_000.0) as usize;
    let mut samples = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let start = Instant::now();
        f();
        samples.push(start.elapsed());
    }
    samples.sort_unstable();
    let at = |tenth: usize| samples[samples.len().saturating_sub(1) * tenth / 10];
    Stats {
        median: at(5),
        p10: at(1),
        p90: at(9),
        iterations,
    }
}

struct Row {
    name: &'static str,
    bytes: usize,
    best: Stats,
}

fn cpu_model() -> String {
    std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|t| {
            t.lines()
                .find(|l| l.starts_with("model name"))
                .map(|l| l.split(':').nth(1).unwrap_or("").trim().to_owned())
        })
        .unwrap_or_else(|| "unknown".to_owned())
}

fn main() {
    let repeat: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(3);
    println!(
        "host: {} ({}) — best median of {repeat} rounds; each round times one operation for about 0.4 s",
        cpu_model(),
        std::env::consts::ARCH
    );
    println!();
    println!("| document — operation | bytes | median µs | p10 µs | p90 µs | MB/s | iterations |");
    println!("|---|---:|---:|---:|---:|---:|---:|");

    for n in [1usize, 16, 2048] {
        let m = data(n);
        let kdl_src = kdl_text(&m);
        let toml_src = toml::to_string(&m).expect("toml serialise");
        let json_src = serde_json::to_string_pretty(&m).expect("json serialise");

        // Correctness gates: every parser must see the same data before it is
        // timed, and the typed views must agree on eight sampled facts.
        let k: KdlManifest = kdl::de::from_str(&kdl_src).expect("kdl typed parse");
        let t: Manifest = toml::from_str(&toml_src).expect("toml typed parse");
        let j: Manifest = serde_json::from_str(&json_src).expect("json typed parse");
        assert_eq!(k.component.len(), n);
        assert_eq!(t.component.len(), n);
        assert_eq!(j.component.len(), n);
        assert_eq!(k.component[0].name, t.component[0].name);
        assert_eq!(k.component[0].version, t.component[0].version);
        assert_eq!(k.component[0].isolation, t.component[0].isolation);
        assert_eq!(k.component[0].enabled, t.component[0].enabled);
        assert_eq!(k.component[0].endpoints, t.component[0].endpoints);
        assert_eq!(k.component[0].bind.class, t.component[0].bind.class);
        assert_eq!(
            k.component[0].restart.max_restarts,
            t.component[0].restart.max_restarts
        );
        assert_eq!(
            k.component[n - 1].quota.threads,
            t.component[n - 1].quota.threads
        );
        let kdl_doc = kdl::KdlDocument::parse(&kdl_src).expect("kdl tree parse");
        assert_eq!(kdl_doc.nodes().len(), n + 1);
        let toml_tree: toml::Table = toml::from_str(&toml_src).expect("toml tree parse");
        assert_eq!(toml_tree["component"].as_array().map(Vec::len), Some(n));
        let json_tree: serde_json::Value =
            serde_json::from_str(&json_src).expect("json tree parse");
        assert_eq!(json_tree["component"].as_array().map(Vec::len), Some(n));
        // `kdl`'s serde serializer is not measured: it refuses this manifest
        // shape outright ("structs cannot be represented as a single KDL
        // value" for a field holding a Vec of structs), so a serializer
        // comparison would compare a capability, not a speed.

        let mut rows: Vec<Row> = Vec::new();
        let mut record = |name: &'static str, bytes: usize, s: Stats| {
            match rows.iter_mut().find(|r| r.name == name) {
                Some(r) if s.median < r.best.median => r.best = s,
                Some(_) => {}
                None => rows.push(Row {
                    name,
                    bytes,
                    best: s,
                }),
            }
        };

        for _ in 0..repeat {
            record("tree — kdl (KdlDocument::parse)", kdl_src.len(), measure(|| {
                let d = kdl::KdlDocument::parse(black_box(&kdl_src)).expect("kdl tree parse");
                black_box(d);
            }));
            record("tree — toml (toml::Table)", toml_src.len(), measure(|| {
                let v = toml::from_str::<toml::Table>(black_box(&toml_src))
                    .expect("toml tree parse");
                black_box(v);
            }));
            record(
                "tree — toml_edit (Document, format-preserving)",
                toml_src.len(),
                measure(|| {
                    let d = toml_edit::Document::parse(black_box(&toml_src))
                        .expect("toml_edit parse");
                    black_box(d);
                }),
            );
            record(
                "tree — json (serde_json::Value)",
                json_src.len(),
                measure(|| {
                    let v = serde_json::from_str::<serde_json::Value>(black_box(&json_src))
                        .expect("json tree parse");
                    black_box(v);
                }),
            );
            record("typed — kdl (kdl::de::from_str)", kdl_src.len(), measure(|| {
                let v =
                    kdl::de::from_str::<KdlManifest>(black_box(&kdl_src)).expect("kdl typed parse");
                black_box(v);
            }));
            record("typed — toml (toml::from_str)", toml_src.len(), measure(|| {
                let v = toml::from_str::<Manifest>(black_box(&toml_src)).expect("toml typed parse");
                black_box(v);
            }));
            record(
                "typed — json (serde_json::from_str)",
                json_src.len(),
                measure(|| {
                    let v = serde_json::from_str::<Manifest>(black_box(&json_src))
                        .expect("json typed parse");
                    black_box(v);
                }),
            );
            record("serialise — toml (toml::to_string)", toml_src.len(), measure(|| {
                let s = toml::to_string(black_box(&t)).expect("toml serialise");
                black_box(s);
            }));
            record(
                "serialise — json (serde_json::to_string_pretty)",
                json_src.len(),
                measure(|| {
                    let s = serde_json::to_string_pretty(black_box(&j)).expect("json serialise");
                    black_box(s);
                }),
            );
        }

        println!(
            "| **components = {n}** — source sizes: kdl {} B, toml {} B, json {} B | | | | | | |",
            kdl_src.len(),
            toml_src.len(),
            json_src.len()
        );
        for r in &rows {
            let s = &r.best;
            println!(
                "| {n} components — {} | {} | {:.1} | {:.1} | {:.1} | {:.1} | {} |",
                r.name,
                r.bytes,
                s.median.as_secs_f64() * 1e6,
                s.p10.as_secs_f64() * 1e6,
                s.p90.as_secs_f64() * 1e6,
                r.bytes as f64 / s.median.as_secs_f64() / 1e6,
                s.iterations
            );
        }
        println!();
    }
}
