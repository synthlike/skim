use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn run(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_skim"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn report(args: &[&str], input: &str) -> Value {
    let out = run(args, input);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn counter_matches_solidity_source() {
    let data = report(
        &[
            "--json",
            "--creation",
            "--selectors",
            "tests/data/counter.json",
            "tests/data/counter.bin",
        ],
        "",
    );
    let rows = data.as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for (row, (name, read, write)) in rows.iter().zip([
        ("setNumber(uint256)", false, true),
        ("number()", true, false),
        ("increment()", true, true),
    ]) {
        assert_eq!(row["signatures"], json!([name]));
        assert_eq!(row["reads"], if read { json!(["0x00"]) } else { json!([]) });
        assert_eq!(
            row["writes"],
            if write { json!(["0x00"]) } else { json!([]) }
        );
        assert_eq!(row["unresolved_jumps"], json!([]));
        assert_eq!(row["truncated"], false);
    }
}

#[test]
fn shared_block_keeps_slots_separate() {
    // Two entrypoints push different keys before jumping to the same SLOAD.
    let rows = report(
        &["--json", "-"],
        "0x6311111111146012576322222222146018575b6001601e565b6002601e565b5400\n",
    );
    assert_eq!(rows[0]["reads"], json!(["0x01"]));
    assert_eq!(rows[1]["reads"], json!(["0x02"]));
}

#[test]
fn report_unknown_slots_jumps_and_collisions() {
    let rows = report(
        &["--json", "--selectors", "tests/data/collision.json"],
        "6342966c68146009575b5f3554505f3556",
    );
    assert_eq!(
        rows[0]["signatures"],
        json!(["burn(uint256)", "collate_propagate_storage(bytes16)"])
    );
    assert_eq!(rows[0]["reads"], json!(["?"]));
    assert_eq!(rows[0]["writes"], json!([]));
    assert_eq!(rows[0]["unresolved_jumps"], json!([16]));
}

#[test]
fn preserve_full_width_slots_and_stop_on_cycles() {
    let hex = format!("6311111111146009575b7f{}54600956", "ff".repeat(32));
    let rows = report(&["--json"], &hex);
    assert_eq!(rows[0]["reads"], json!([format!("0x{}", "ff".repeat(32))]));
    assert_eq!(rows[0]["truncated"], false);
}

#[test]
fn ignore_invalid_destinations_and_push_data() {
    assert_eq!(report(&["--json"], "631111111114600a57605b5400"), json!([]));
    let out = run(&[], "6311111111146009575b61545500");
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("READS"));
    assert!(text.contains("0x11111111"));
    assert!(!text.contains('?'));
}

#[test]
fn errors_are_not_reports() {
    for out in [
        run(&["--json"], "xyz"),
        run(&["--selectors", "Cargo.toml"], "00"),
    ] {
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).starts_with("skim:"));
    }
}

#[test]
fn mapping_accesses_match_the_solidity_fixture() {
    let rows = report(
        &[
            "--json",
            "--creation",
            "tests/data/mappings.bin",
            "--selectors",
            "tests/data/mappings.json",
        ],
        "",
    );
    assert_eq!(rows.as_array().unwrap().len(), 9);
    for row in rows.as_array().unwrap() {
        let (key, read, write) = match row["signatures"][0].as_str().unwrap() {
            "balances(address)" | "getBalance(address)" => ("map[0x00]", true, false),
            "setBalance(address,uint256)" => ("map[0x00]", false, true),
            "owners(uint256)" | "getOwner(uint256)" => ("map[0x01]", true, false),
            // Solidity reads before masking in the 160-bit address.
            "setOwner(uint256,address)" => ("map[0x01]", true, true),
            "allowances(address,address)" | "getAllowance(address,address)" => {
                ("map[0x02][*]", true, false)
            }
            "setAllowance(address,address,uint256)" => ("map[0x02][*]", false, true),
            name => panic!("unexpected signature {name}"),
        };
        assert_eq!(row["reads"], if read { json!([key]) } else { json!([]) });
        assert_eq!(row["writes"], if write { json!([key]) } else { json!([]) });
        assert_eq!(row["unresolved_jumps"], json!([]));
        assert_eq!(row["truncated"], false);
    }
}

#[test]
fn require_two_intact_words_and_a_matching_hash_range() {
    for body in [
        "600160205260405f20",               // missing key
        "60016020525f5f5260205f20",         // array-style hash
        "60016020525f5f526040602020",       // different offset
        "60016020525f5f525f60215360405f20", // byte overwrite
        "60016020525f5f525b60405f20",       // new block
        "60016020525f5f5260405f20600101",   // nonzero field offset
    ] {
        let rows = report(&["--json"], &format!("6311111111146009575b{body}5400"));
        assert_eq!(rows[0]["reads"], json!(["?"]), "{body}");
    }
}

#[test]
fn slot_view_groups_functions_and_keeps_signatures() {
    let data = report(
        &[
            "--json",
            "--slots",
            "--creation",
            "tests/data/mappings.bin",
            "--selectors",
            "tests/data/mappings.json",
        ],
        "",
    );
    let slots = &data["slots"];
    assert_eq!(slots.as_object().unwrap().len(), 3);
    assert_eq!(slots["map[0x01]"]["readers"].as_array().unwrap().len(), 3);
    assert_eq!(
        slots["map[0x02][*]"]["writers"][0]["signatures"],
        json!(["setAllowance(address,address,uint256)"])
    );
    assert_eq!(data["gaps"], json!([]));
    let out = run(&["--slots", "--creation", "tests/data/counter.bin"], "");
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.lines().count(), 2);
    assert!(text.contains("READERS") && text.contains("WRITERS"));
    assert_eq!(text.matches("0xd09de08a").count(), 2);
}

#[test]
fn slot_report_keeps_unknown_keys_separate_and_reports_incomplete_functions() {
    let args = ["--json", "--slots"];
    let result = report(&args, "6311111111146009575b5f355400");
    assert_eq!(result["slots"], json!({}));
    assert_eq!(result["unknown"]["readers"][0]["selector"], "0x11111111");
    let result = report(&args, "6311111111146009575b56");
    assert_eq!(result["gaps"][0]["unresolved_jumps"], json!([10]));
    assert_eq!(result["gaps"][0]["function"]["entry"], 9);
}
