use super::super::test_support::{Fixture, share};
use super::common::hermes;
use crate::files::test_support::any_langs;
use crate::plugin::PluginId;

#[tokio::test]
async fn names_a_bot_gives_are_cleaned_like_uploaded_ones() {
    let f = Fixture::new();
    f.put("photos/a.jpg", b"photo");
    let named = |name: &'static str| {
        let files = f.files.clone();
        async move {
            files
                .register_share(
                    &hermes(),
                    share("photos/a.jpg"),
                    Some(name),
                    None,
                    &any_langs(),
                )
                .await
                .unwrap()
                .name
        }
    };
    // 第一次登记时的名字留在记录里，所以每次换一个 Bot。
    assert_eq!(named("exe.\u{202E}gpj").await, "exe.gpj");

    let plugin = PluginId::parse("app.immich").unwrap();
    f.host
        .services
        .lock()
        .unwrap()
        .insert(plugin.as_str().to_owned(), Default::default());
    let record = f
        .files
        .register_resource(
            &hermes(),
            &plugin,
            "immich://a",
            None,
            "../a\u{200B}b\u{2066}.png\n",
            None,
            None,
            &any_langs(),
        )
        .await
        .unwrap();
    assert_eq!(record.name, "ab.png");
}
