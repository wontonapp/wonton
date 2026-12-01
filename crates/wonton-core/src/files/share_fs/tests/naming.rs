//! 名字：临时名字只由上传编号派生，设备的名字不占私有名字，客户端名字清理。

use super::*;

/// 临时文件名由上传编号派生，和文件名无关。
#[test]
fn the_temporary_name_does_not_depend_on_the_file_name() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    let owners = format!("{UPLOAD_TEMP_PREFIX}a.txt");
    fs::write(transfers.join(&owners), "the owner's").unwrap();
    assert_eq!(copy_upload(&f, "content", "a.txt").0, "a.txt");
    f.shares.remove_upload_temp(ID).unwrap();
    assert_eq!(
        fs::read_to_string(transfers.join(&owners)).unwrap(),
        "the owner's"
    );

    let long = sanitize_name(&format!("{}.bin", "长".repeat(200)));
    assert!(long.len() > 230);
    fs::write(transfers.join(&long), "taken").unwrap();
    let (name, _) = copy_upload(&f, "other content", &long);
    assert!(name.contains(" (1)"), "{name}");
    assert!(name.len() <= 255);
}

/// 设备声明的名字不能占另一个上传的临时文件，否则那个上传结束时会把它当临时文件删掉。
#[test]
fn a_name_from_a_device_cannot_take_a_private_name() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    let claimed = sanitize_name(&format!("{UPLOAD_TEMP_PREFIX}{OTHER_ID}"));
    assert!(!claimed.starts_with(PRIVATE_PREFIX), "{claimed}");
    let size = put_upload(&f, ID, "mine");
    assert_eq!(place(&f, ID, size, &claimed).unwrap().0, claimed);
    f.shares.remove_upload_temp(OTHER_ID).unwrap();
    assert_eq!(
        fs::read_to_string(transfers.join(&claimed)).unwrap(),
        "mine"
    );
    assert_eq!(sanitize_name(".WONTON-delete-abc"), "WONTON-delete-abc");
    // 别的点开头的名字不受影响。
    assert_eq!(sanitize_name(".wontonrc"), ".wontonrc");
}

#[test]
fn names_from_clients_are_cleaned_up() {
    assert_eq!(sanitize_name("../../etc/passwd"), "passwd");
    assert_eq!(sanitize_name("C:\\Users\\me\\a.txt"), "a.txt");
    assert_eq!(sanitize_name("a\u{0}b\nc.txt"), "abc.txt");
    assert_eq!(sanitize_name(""), "file");
    assert_eq!(sanitize_name(".."), "file");
    assert_eq!(sanitize_name("dir/"), "file");
    assert_eq!(sanitize_name("  照片.jpg "), "照片.jpg");
    let long = format!("{}.jpg", "长".repeat(200));
    let cleaned = sanitize_name(&long);
    assert!(cleaned.len() <= MAX_NAME_BYTES, "{}", cleaned.len());
    assert!(cleaned.ends_with("长.jpg"));
    // 显示时能把名字反过来的 bidi 字符、让两个名字看着一样的零宽字符。
    assert_eq!(sanitize_name("exe.\u{202E}gpj"), "exe.gpj");
    assert_eq!(sanitize_name("\u{2066}a\u{2069}.txt"), "a.txt");
    assert_eq!(sanitize_name("a\u{200B}b\u{FEFF}\u{200D}.txt"), "ab.txt");
    assert_eq!(sanitize_name("\u{202E}"), "file");
    // 标签字符、蒙古文分隔符、行间注解符、行分隔符、私有区、韩文填充字符、组合用字素连接符。
    for hidden in [
        '\u{E0041}',
        '\u{180E}',
        '\u{FFF9}',
        '\u{FFFB}',
        '\u{2028}',
        '\u{2029}',
        '\u{E000}',
        '\u{115F}',
        '\u{1160}',
        '\u{3164}',
        '\u{FFA0}',
        '\u{034F}',
    ] {
        assert_eq!(
            sanitize_name(&format!("a{hidden}b.txt")),
            "ab.txt",
            "{hidden:?}"
        );
    }
    assert_eq!(sanitize_name("\u{3164}"), "file");
    // 其余的 Default_Ignorable_Code_Point：看不见，也不属于上面的类别。
    for hidden in [
        '\u{17B4}',
        '\u{180B}',
        '\u{FE00}',
        '\u{FE0E}',
        '\u{FFF0}',
        '\u{1BCA0}',
        '\u{1D173}',
        '\u{E0100}',
    ] {
        assert_eq!(
            sanitize_name(&format!("a{hidden}b.txt")),
            "ab.txt",
            "{hidden:?}"
        );
    }
    // emoji 的样式选择符留着。
    assert_eq!(
        sanitize_name("\u{2764}\u{FE0F}.txt"),
        "\u{2764}\u{FE0F}.txt"
    );
}
