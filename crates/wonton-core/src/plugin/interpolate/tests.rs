use serde_json::Value;

use super::vars::record;
use super::*;

fn vars() -> Vars {
    [
        ("A", "1"),
        ("EMPTY", ""),
        ("WONTON_APP_DATA", "/srv/apps/x"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect()
}

#[test]
fn expands_compose_forms() {
    let v = vars();
    let cases = [
        (
            "${WONTON_APP_DATA}/upload:/data",
            "/srv/apps/x/upload:/data",
        ),
        ("$A-$A", "1-1"),
        ("cost $$5", "cost $5"),
        ("${MISSING:-d}", "d"),
        ("${EMPTY:-d}", "d"),
        ("${EMPTY-d}", ""),
        ("${MISSING-${A}}", "1"),
        ("${A:+set}", "set"),
        ("${EMPTY:+set}", ""),
        ("${EMPTY+set}", "set"),
        ("${MISSING:-${MISSING2:-deep}}", "deep"),
    ];
    for (input, expected) in cases {
        assert_eq!(
            interpolate(input, &v, &mut UsedVars::new()).unwrap(),
            expected,
            "{input}"
        );
    }
}

#[test]
fn missing_and_required_variables_fail() {
    let v = vars();
    let missing = |name: &str| InterpolateError::Missing {
        name: name.to_owned(),
        path: String::new(),
    };
    assert_eq!(
        interpolate("${NOPE}", &v, &mut UsedVars::new()),
        Err(missing("NOPE"))
    );
    assert_eq!(
        interpolate("$NOPE", &v, &mut UsedVars::new()),
        Err(missing("NOPE"))
    );
    assert!(matches!(
        interpolate("${EMPTY:?必须设置}", &v, &mut UsedVars::new()),
        Err(InterpolateError::Required { .. })
    ));
    for bad in ["${", "${A", "$-x", "${:-x}", "${A!x}"] {
        assert!(
            matches!(
                interpolate(bad, &v, &mut UsedVars::new()),
                Err(InterpolateError::Syntax { .. })
            ),
            "{bad}"
        );
    }
}

/// 走一遍插值，取回 `Syntax` 错误的字段路径和位置信息。
fn syntax_of(value: &mut Value) -> (String, SyntaxError) {
    let err = interpolate_value(value, &vars(), &mut UsedVars::new()).unwrap_err();
    let InterpolateError::Syntax { err, path } = err else {
        panic!("{err:?}")
    };
    (path, err)
}

/// 错误带字段路径和出错位置：路径由映射的键和序列的下标拼出来，偏移按字符数，
/// 长字符串只留出错处前后的片段。
#[test]
fn syntax_errors_carry_path_and_offset() {
    // 嵌套映射：路径用点连。
    let (path, err) = syntax_of(&mut serde_json::json!({
        "app": {"environment": {"CMD": "$@"}}
    }));
    assert_eq!(path, "app.environment.CMD");
    assert_eq!(err.offset, 0);
    assert!(err.shell_dollar, "{}", err.snippet);

    // 序列：下标写成 [n]。
    let (path, err) = syntax_of(&mut serde_json::json!({
        "entrypoint": ["sh", "-c", "echo $@"]
    }));
    assert_eq!(path, "entrypoint[2]");
    assert_eq!(err.offset, 5);
    assert_eq!(err.snippet, "echo $@");
    // 给人看的“第 N 个字符”从 1 数：`$` 是第 6 个。
    assert!(err.to_string().contains("第 6 个字符"), "{}", err);

    // 多行字符串：换行按一个字符算，片段里显示成 \n。
    let (path, err) = syntax_of(&mut serde_json::json!({
        "entrypoint": ["sh", "-c", "echo hi\nexec $@"]
    }));
    assert_eq!(path, "entrypoint[2]");
    assert_eq!(err.offset, 13);
    assert_eq!(err.snippet, "echo hi\\nexec $@");

    // 中文按字符数，不按字节。
    let (path, err) = syntax_of(&mut serde_json::json!({"command": "你好，世界 $@"}));
    assert_eq!(path, "command");
    assert_eq!(err.offset, 6);
    assert_eq!(err.snippet, "你好，世界 $@");

    // 整条长字符串不再出现在错误里：片段截在出错处前后各 20 个字符，截掉的部分用 … 标出。
    let long = format!("{}$@{}", "x".repeat(100), "y".repeat(100));
    let (path, err) = syntax_of(&mut serde_json::json!({"entrypoint": [long]}));
    assert_eq!(path, "entrypoint[0]");
    assert_eq!(err.offset, 100);
    assert_eq!(
        err.snippet,
        format!("…{}$@{}…", "x".repeat(20), "y".repeat(19))
    );
}

/// `$` 后面跟 shell 的写法时提示用 `$$` 转义；其他格式错误不提示。
#[test]
fn shell_syntax_hints_at_escaping_the_dollar() {
    for input in ["$(cmd)", "$@", "$*", "$#", "$?", "$!", "$-", "$1"] {
        let Err(InterpolateError::Syntax { err, .. }) =
            interpolate(input, &vars(), &mut UsedVars::new())
        else {
            panic!("{input}")
        };
        assert!(err.shell_dollar, "{input}");
    }
    for input in ["${", "${A", "${:-x}", "${A!x}"] {
        let Err(InterpolateError::Syntax { err, .. }) =
            interpolate(input, &vars(), &mut UsedVars::new())
        else {
            panic!("{input}")
        };
        assert!(!err.shell_dollar, "{input}");
    }
}

/// 未定义的变量也带路径，定位到引用它的字段。
#[test]
fn missing_variables_carry_the_field_path() {
    let mut doc = serde_json::json!({"environment": {"TOKEN": "$NOPE"}});
    assert_eq!(
        interpolate_value(&mut doc, &vars(), &mut UsedVars::new()),
        Err(InterpolateError::Missing {
            name: "NOPE".into(),
            path: "environment.TOKEN".into(),
        })
    );
}

#[test]
fn walks_nested_json_values_only() {
    let mut doc = serde_json::json!({"${A}": ["$A", {"k": "${A}"}, 3, true, null]});
    interpolate_value(&mut doc, &vars(), &mut UsedVars::new()).unwrap();
    assert_eq!(
        doc,
        serde_json::json!({"${A}": ["1", {"k": "1"}, 3, true, null]})
    );
}

#[test]
fn required_references_include_branches_but_not_optional_names_or_literal_text() {
    let mut found = UsedVars::new();
    references(
        "$A ${B:-${C}} ${D+${E}} $${F} ${G:?${H}} ${I?${J}}",
        &mut |name| record(&mut found, name),
    )
    .unwrap();
    let expected: UsedVars = ["A", "C", "E", "G", "I"].map(String::from).into();
    assert_eq!(found, expected);
}

#[test]
fn reference_scanning_rejects_the_same_invalid_tokens_as_interpolation() {
    for input in ["${", "${A", "$-x", "${:-x}", "${A!x}"] {
        let scan = references(input, &mut |_| {}).unwrap_err();
        let evaluate = interpolate(input, &vars(), &mut UsedVars::new()).unwrap_err();
        assert_eq!(scan, evaluate, "{input}");
    }
}
