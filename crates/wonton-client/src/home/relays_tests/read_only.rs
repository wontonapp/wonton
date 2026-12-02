//! 只读规则：整张表由环境变量固定、或某条被核心标成不能改时，编辑当场拒绝。

use super::super::*;
use super::common::{entry, view};

#[test]
fn a_locked_table_rejects_every_edit() {
    let mut view = view(vec![entry("https://relay.example.org/", 0)]);
    view.locked_by_env = true;
    assert!(matches!(
        add(
            &mut view,
            "https://second.example.org".into(),
            None,
            None,
            None
        ),
        Err(CoreError::NotReady { .. })
    ));
    assert!(matches!(
        update(
            &mut view,
            "https://relay.example.org".into(),
            None,
            None,
            None
        ),
        Err(CoreError::NotReady { .. })
    ));
    assert!(matches!(
        remove(&mut view, "https://relay.example.org".into()),
        Err(CoreError::NotReady { .. })
    ));
    assert!(matches!(
        move_entry(&mut view, "https://relay.example.org".into(), 1, None),
        Err(CoreError::NotReady { .. })
    ));
    assert!(matches!(
        set_n0(&mut view, true),
        Err(CoreError::NotReady { .. })
    ));
}

#[test]
fn an_entry_the_core_marks_read_only_cannot_be_changed() {
    let mut view = view(vec![entry("https://relay.example.org/", 0)]);
    view.entries[0].editable = false;
    assert!(matches!(
        update(
            &mut view,
            "https://relay.example.org".into(),
            None,
            Some(1),
            None
        ),
        Err(CoreError::NotReady { .. })
    ));
    assert!(matches!(
        remove(&mut view, "https://relay.example.org".into()),
        Err(CoreError::NotReady { .. })
    ));
    assert!(matches!(
        move_entry(&mut view, "https://relay.example.org".into(), 1, None),
        Err(CoreError::NotReady { .. })
    ));
}
