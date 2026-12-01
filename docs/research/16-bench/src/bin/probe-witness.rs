//! Probe: what does the serde deserializer actually produce for each node
//! shape? Deserialize into serde_json::Value as a neutral witness.
//!
//! Findings (kdl-rs 6.7.1): a document is a map keyed by top-level node
//! names; a node's properties and children merge into one map under PLAIN
//! names; a node with one argument is a scalar; a flag child is `true`.
// SPDX-License-Identifier: Apache-2.0 OR MIT

fn main() {
    let cases: [(&str, &str); 5] = [
        (
            "props + children",
            "component name=\"x\" version=\"1.0\" {\n    endpoints \"a\" \"b\"\n}\n",
        ),
        ("children only", "component {\n    endpoints \"a\" \"b\"\n}\n"),
        ("props only", "component name=\"x\" version=\"1.0\"\n"),
        ("one arg only", "component \"x\"\n"),
        ("flag child", "component {\n    enabled\n}\n"),
    ];
    for (label, src) in cases {
        match kdl::de::from_str::<serde_json::Value>(src) {
            Ok(v) => println!("{label}:\n  {v}"),
            Err(e) => println!("{label}: FAIL — {e}"),
        }
    }
}
