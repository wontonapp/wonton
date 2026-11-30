//! 压缩包识别的行为测试。

use std::io::{Cursor, Write};

use super::entries::MAX_ENTRIES;
use super::open::MAX_UNPACKED_BYTES;
use super::*;
use crate::l10n::CATALOG;
use crate::plugin::languages::Languages;
use crate::plugin::package_files::{MAX_FILE_BYTES, PackageFiles};

fn langs() -> Languages {
    Languages::default()
}

/// 测试断言用的目录消息（默认语言是英文，期望值也从目录生成）。
fn message(id: &str, args: &[(&str, &str)]) -> String {
    let lang = crate::l10n::lang(&langs());
    let args: Vec<(&str, wonton_l10n::Arg<'_>)> =
        args.iter().map(|(k, v)| (*k, (*v).into())).collect();
    CATALOG.format(lang, id, &args)
}

const COMPOSE: &[u8] = b"services: {}";

fn tar_of(entries: &[(&str, tar::EntryType, &[u8])]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for (path, kind, data) in entries {
        let mut header = tar::Header::new_ustar();
        header.as_old_mut().name[..path.len()].copy_from_slice(path.as_bytes());
        header.set_entry_type(*kind);
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        if *kind == tar::EntryType::Symlink {
            header.set_link_name("/etc/passwd").unwrap();
        }
        header.set_cksum();
        builder.append(&header, *data).unwrap();
    }
    builder.into_inner().unwrap()
}

fn gz(data: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (path, data) in entries {
        writer.start_file(*path, options).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn read_all(body: &[u8], wanted: &[&str]) -> Result<(String, PackageFiles), String> {
    let langs = langs();
    let archive = Archive::open(body)?;
    let root = archive.root(&langs)?;
    let wanted: Vec<String> = wanted.iter().map(ToString::to_string).collect();
    let files = archive.read(&root, &wanted, &langs)?;
    Ok((root, files))
}

#[test]
fn tar_gzip_and_zip_are_recognized_by_their_content() {
    let regular = tar::EntryType::Regular;
    let tar = tar_of(&[
        ("./docker-compose.yml", regular, COMPOSE),
        ("./icon.png", regular, b"png"),
    ]);
    let zip = zip_of(&[("docker-compose.yml", COMPOSE), ("icon.png", b"png")]);
    for body in [tar.clone(), gz(&tar), zip] {
        assert!(is_archive(&body));
        let (root, files) = read_all(&body, &["docker-compose.yml", "icon.png"]).unwrap();
        assert_eq!(root, "");
        assert_eq!(files["icon.png"], b"png");
        assert_eq!(files["docker-compose.yml"], COMPOSE);
    }
    assert!(!is_archive(b"services:\n  a:\n    image: x\n"));
}

#[test]
fn a_single_top_level_folder_is_the_root_and_macos_metadata_is_ignored() {
    let body = zip_of(&[
        ("repo-1.0/docker-compose.yml", COMPOSE),
        ("repo-1.0/icon.png", b"png"),
        ("__MACOSX/docker-compose.yml", b"resource fork"),
    ]);
    let (root, files) = read_all(&body, &["docker-compose.yml", "icon.png"]).unwrap();
    assert_eq!(root, "repo-1.0/");
    assert_eq!(files["docker-compose.yml"], COMPOSE);

    let two = zip_of(&[
        ("a/docker-compose.yml", COMPOSE),
        ("b/docker-compose.yml", COMPOSE),
    ]);
    assert_eq!(
        read_all(&two, &[]).unwrap_err(),
        message("plugin-install-arch-two-roots", &[("a", "a"), ("b", "b")])
    );
    assert!(read_all(&zip_of(&[("x", b"y")]), &[]).is_err());
}

#[test]
fn only_referenced_files_are_read_so_a_whole_repository_can_be_uploaded() {
    let big = vec![b'x'; MAX_FILE_BYTES as usize + 1];
    let regular = tar::EntryType::Regular;
    let tar = tar_of(&[
        ("docker-compose.yml", regular, COMPOSE),
        ("screenshots/big.png", regular, &big),
        ("link", tar::EntryType::Symlink, b""),
    ]);
    let (_, files) = read_all(&tar, &["docker-compose.yml"]).unwrap();
    assert_eq!(files.len(), 1);

    let zip = zip_of(&[("docker-compose.yml", COMPOSE), ("big.bin", &big)]);
    assert_eq!(read_all(&zip, &["docker-compose.yml"]).unwrap().1.len(), 1);
}

#[test]
fn referenced_files_are_still_held_to_the_package_rules() {
    let big = vec![b'x'; MAX_FILE_BYTES as usize + 1];
    let regular = tar::EntryType::Regular;
    let compose = ("docker-compose.yml", regular, COMPOSE);

    let oversized = tar_of(&[compose, ("big.bin", regular, &big)]);
    assert!(read_all(&oversized, &["big.bin"]).is_err());

    let link = tar_of(&[compose, ("icon.png", tar::EntryType::Symlink, b"")]);
    let err = read_all(&link, &["icon.png"]).unwrap_err();
    assert!(
        err.contains(&message("plugin-install-arch-symlink", &[])),
        "{err}"
    );

    let twice = tar_of(&[compose, ("a", regular, b"1"), ("a", regular, b"2")]);
    assert_eq!(
        read_all(&twice, &["a"]).unwrap_err(),
        message("plugin-install-arch-duplicate-file", &[("rel", "a")])
    );

    let escape = tar_of(&[compose, ("../a", regular, b"x")]);
    assert!(read_all(&escape, &["a"]).unwrap().1.is_empty());
}

#[test]
fn archives_that_unpack_too_big_or_hold_too_many_entries_are_refused() {
    let bomb = gz(&vec![0; MAX_UNPACKED_BYTES as usize + 1]);
    assert!(bomb.len() < MAX_ARCHIVE_BYTES);
    assert!(
        Archive::open(&bomb)
            .err()
            .unwrap()
            .contains("unpacks to more than")
    );

    let entries: Vec<(String, &[u8])> = (0..=MAX_ENTRIES)
        .map(|i| (format!("f{i}"), b"".as_slice()))
        .collect();
    let entries: Vec<(&str, &[u8])> = entries.iter().map(|(p, d)| (p.as_str(), *d)).collect();
    let many = zip_of(&entries);
    assert!(read_all(&many, &[]).unwrap_err().contains("more than"));
}
