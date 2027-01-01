use std::fs;

use anyhow::Result;

use super::{
    create_link_for_virtual_path, link_from_node, read_storbyte_link, resolve_link_virtual_path,
    write_storbyte_link,
};
use crate::metadata::{AccountRow, MetadataDb};

const ACCOUNT_ID: &str = "account-a";
const REMOTE_ID: &str = "remote-report";
const SAVED_PATH: &str = r"\Docs\report.txt";
const MOVED_PATH: &str = r"\Archive\renamed.txt";

fn add_account(db: &MetadataDb, id: &str) -> Result<()> {
    db.upsert_account(&AccountRow {
        id: id.into(),
        email: format!("{id}@example.test"),
        provider: "google".into(),
        status: "connected".into(),
        priority: 1,
        quota_bytes: None,
        usage_bytes: None,
        last_indexed_at: None,
        change_page_token: None,
        drive_root_id: None,
    })
}

fn add_file(db: &MetadataDb, account_id: &str, name: &str, path: &str) -> Result<i64> {
    let (id, _) = db.insert_node(
        None,
        name,
        path,
        false,
        32,
        Some("text/plain"),
        REMOTE_ID,
        account_id,
        None,
        None,
    )?;
    Ok(id)
}

fn fixture() -> Result<(tempfile::TempDir, MetadataDb, i64)> {
    let dir = tempfile::tempdir()?;
    let db = MetadataDb::open(&dir.path().join("metadata.sqlite"))?;
    add_account(&db, ACCOUNT_ID)?;
    let node_id = add_file(&db, ACCOUNT_ID, "report.txt", SAVED_PATH)?;
    Ok((dir, db, node_id))
}

#[test]
fn opens_a_link_when_its_saved_path_is_current() -> Result<()> {
    let (dir, db, _) = fixture()?;
    let path = create_link_for_virtual_path(&db, SAVED_PATH, dir.path())?;
    let link = read_storbyte_link(&path)?;
    assert_eq!(resolve_link_virtual_path(&db, &link)?, SAVED_PATH);
    Ok(())
}

#[test]
fn opens_the_current_path_after_a_move_and_rename() -> Result<()> {
    let (dir, db, node_id) = fixture()?;
    let path = create_link_for_virtual_path(&db, SAVED_PATH, dir.path())?;
    db.rename_node(node_id, "renamed.txt", MOVED_PATH)?;
    let link = read_storbyte_link(&path)?;
    assert_eq!(resolve_link_virtual_path(&db, &link)?, MOVED_PATH);
    Ok(())
}

#[test]
fn does_not_open_another_accounts_file_at_the_saved_path() -> Result<()> {
    let (dir, db, node_id) = fixture()?;
    let path = create_link_for_virtual_path(&db, SAVED_PATH, dir.path())?;
    db.rename_node(node_id, "renamed.txt", MOVED_PATH)?;
    add_account(&db, "account-b")?;
    add_file(&db, "account-b", "report.txt", SAVED_PATH)?;
    let link = read_storbyte_link(&path)?;
    assert_eq!(resolve_link_virtual_path(&db, &link)?, MOVED_PATH);
    Ok(())
}

#[test]
fn reports_when_the_file_is_missing_from_the_index() -> Result<()> {
    let (dir, db, _) = fixture()?;
    let path = create_link_for_virtual_path(&db, SAVED_PATH, dir.path())?;
    db.delete_node_by_path(SAVED_PATH)?;
    let link = read_storbyte_link(&path)?;
    let error = resolve_link_virtual_path(&db, &link).unwrap_err();
    assert!(error.to_string().contains("no longer indexed"), "{error}");
    Ok(())
}

#[test]
fn reports_when_the_indexed_account_is_disconnected() -> Result<()> {
    let (dir, db, _) = fixture()?;
    let path = create_link_for_virtual_path(&db, SAVED_PATH, dir.path())?;
    db.set_account_status(ACCOUNT_ID, "disconnected")?;
    let link = read_storbyte_link(&path)?;
    let error = resolve_link_virtual_path(&db, &link).unwrap_err();
    assert!(error.to_string().contains("disconnected"), "{error}");
    Ok(())
}

#[test]
fn preserves_all_fields_through_a_write_and_read() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let link = link_from_node(
        ACCOUNT_ID,
        REMOTE_ID,
        "report.txt",
        32,
        Some("text/plain".into()),
        SAVED_PATH,
    );
    let path = write_storbyte_link(dir.path(), &link)?;
    let read = read_storbyte_link(&path)?;
    assert_eq!(read.v, 1);
    assert_eq!(read.app, "Storbyte");
    assert_eq!(read.account_id, ACCOUNT_ID);
    assert_eq!(read.remote_id, REMOTE_ID);
    assert_eq!(read.name, "report.txt");
    assert_eq!(read.size, 32);
    assert_eq!(read.mime.as_deref(), Some("text/plain"));
    assert_eq!(read.virtual_path, SAVED_PATH);
    Ok(())
}

#[test]
fn replaces_characters_windows_forbids_in_filenames() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let name = r#"a<b>c:d"e/f\g|h?i*j"#;
    let link = link_from_node(ACCOUNT_ID, REMOTE_ID, name, 0, None, SAVED_PATH);
    let path = write_storbyte_link(dir.path(), &link)?;
    assert_eq!(path, dir.path().join("a_b_c_d_e_f_g_h_i_j.storbytelink"));
    Ok(())
}

#[test]
fn fails_to_read_a_missing_link_file() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let result = read_storbyte_link(&dir.path().join("missing.storbytelink"));
    assert!(result.is_err());
    Ok(())
}

#[test]
fn fails_to_read_invalid_json() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("broken.storbytelink");
    fs::write(&path, "not json")?;
    assert!(read_storbyte_link(&path).is_err());
    Ok(())
}

#[test]
fn refuses_to_link_a_path_that_is_not_indexed() -> Result<()> {
    let (dir, db, _) = fixture()?;
    let error = create_link_for_virtual_path(&db, MOVED_PATH, dir.path()).unwrap_err();
    assert!(error.to_string().contains("path not found"), "{error}");
    Ok(())
}

#[test]
fn refuses_to_link_a_directory() -> Result<()> {
    let (dir, db, _) = fixture()?;
    db.insert_node(
        None,
        "Folder",
        r"\Folder",
        true,
        0,
        None,
        "remote-folder",
        ACCOUNT_ID,
        None,
        None,
    )?;
    let error = create_link_for_virtual_path(&db, r"\Folder", dir.path()).unwrap_err();
    assert!(error.to_string().contains("directory"), "{error}");
    Ok(())
}
