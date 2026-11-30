use super::*;

#[test]
fn ls_refs_requests_and_responses_are_pkt_lines() {
    assert_eq!(
        ls_refs_request(),
        "0014command=ls-refs\n00010009peel\n001aref-prefix refs/tags/\n0000"
    );
    let a = "a".repeat(40);
    let b = "b".repeat(40);
    let body = [
        pkt_line(&format!("{a} refs/tags/v1.0.0\n")),
        pkt_line(&format!("{a} refs/tags/v1.1.0 peeled:{b}\n")),
        "0000".to_owned(),
    ]
    .concat();
    assert_eq!(
        parse_ls_refs(body.as_bytes()).unwrap(),
        [
            Tag {
                name: "v1.0.0".into(),
                commit: a.clone()
            },
            Tag {
                name: "v1.1.0".into(),
                commit: b
            },
        ]
    );
    assert!(parse_ls_refs(pkt_line(&format!("{a} refs/tags/v1\n")).as_bytes()).is_err());
}
