//! Probe: which KDL spellings parse, and which deserialize through serde?
//!
//! Findings (kdl-rs 6.7.1, KDL 2.0): bare `true`/`false` are REJECTED with
//! "Expected identifier string"; quoted "false" parses; a node with a single
//! argument plus properties fails to deserialize into a struct.
// SPDX-License-Identifier: Apache-2.0 OR MIT

use serde::Deserialize;

#[derive(Deserialize)]
#[allow(dead_code)]
struct Doc {
    component: Vec<Node>,
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct Node {
    #[serde(rename = "#0")]
    name: String,
    #[serde(rename = "#@version")]
    version: String,
    #[serde(rename = "#@enabled")]
    enabled: bool,
}

fn main() {
    let cases: [(&str, &str); 6] = [
        ("bare false property", "component \"x\" enabled=false\n"),
        ("bare true property", "component \"x\" enabled=true\n"),
        ("quoted false property", "component \"x\" enabled=\"false\"\n"),
        ("children block", "component \"x\" version=\"1.0\" enabled=false {\n}\n"),
        (
            "full node",
            "component \"x\" version=\"1.0\" isolation=\"fused\" enabled=false {\n    endpoints \"a\" \"b\"\n}\n",
        ),
        ("plain args only", "component \"x\" version=\"1.0\"\n"),
    ];
    for (label, src) in cases {
        let tree = match kdl::KdlDocument::parse(src) {
            Ok(_) => "OK".to_owned(),
            Err(e) => format!("ERR: {e}"),
        };
        let typed = match kdl::de::from_str::<Doc>(src) {
            Ok(_) => "OK".to_owned(),
            Err(e) => format!("ERR: {e}"),
        };
        println!("{label}\n  tree: {tree}\n  typed: {typed}");
    }
}
