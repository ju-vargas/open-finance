//! A pasta do banco e o nome do serviço no cofre (UI2, UI3).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use adapters::{data_location_in, keychain_service};
use std::path::Path;

#[cfg(unix)]
#[test]
fn the_service_name_format_is_frozen() {
    // Mudar este valor faz o app pedir o código de recuperação (UI3).
    assert_eq!(
        keychain_service(Path::new("/home/ana/.local/share/financas/financas.db")),
        "financas:a62893034eb374d3"
    );
}

#[test]
fn each_database_has_its_own_service_name() {
    let a = keychain_service(Path::new("/a/financas/financas.db"));
    let b = keychain_service(Path::new("/b/financas/financas.db"));
    assert_ne!(a, b);
    assert!(a.starts_with("financas:"));
    assert_eq!(a.len(), "financas:".len() + 16);
}

#[test]
fn the_database_lives_in_a_financas_folder_of_the_data_directory() {
    let base = tempfile::tempdir().unwrap();
    let location = data_location_in(base.path()).unwrap();
    let folder = base.path().canonicalize().unwrap().join("financas");
    assert!(folder.is_dir());
    assert_eq!(location.database(), folder.join("financas.db"));
    assert_eq!(
        location.keychain_service(),
        keychain_service(&folder.join("financas.db"))
    );
}

#[test]
fn a_missing_data_directory_is_created() {
    let base = tempfile::tempdir().unwrap();
    let nested = base.path().join("ainda").join("nao").join("existe");
    let location = data_location_in(&nested).unwrap();
    assert!(location.database().parent().unwrap().is_dir());
}

#[test]
fn the_same_folder_by_another_path_gets_the_same_service_name() {
    let base = tempfile::tempdir().unwrap();
    std::fs::create_dir(base.path().join("outra")).unwrap();
    let direct = data_location_in(base.path()).unwrap();
    let roundabout = data_location_in(&base.path().join("outra").join("..")).unwrap();
    assert_eq!(direct.database(), roundabout.database());
    assert_eq!(direct.keychain_service(), roundabout.keychain_service());
}

#[cfg(unix)]
#[test]
fn only_the_owner_can_enter_the_folder() {
    use std::os::unix::fs::PermissionsExt;
    let base = tempfile::tempdir().unwrap();
    let folder = base.path().join("financas");
    std::fs::create_dir(&folder).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    data_location_in(base.path()).unwrap();
    let mode = std::fs::metadata(&folder).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}

#[test]
fn a_data_directory_that_is_a_file_is_an_error() {
    let base = tempfile::tempdir().unwrap();
    let file = base.path().join("arquivo");
    std::fs::write(&file, b"x").unwrap();
    assert!(data_location_in(&file).is_err());
}
