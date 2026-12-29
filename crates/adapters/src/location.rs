//! Onde fica o banco e o nome do serviço dele no cofre (UI2, UI3).

use std::fmt;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

const FOLDER: &str = "financas";
const FILE: &str = "financas.db";
const SERVICE_PREFIX: &str = "financas:";
/// Troca a pasta de dados, para abrir um banco de teste à mão (UI2).
pub const DATA_DIR_VARIABLE: &str = "FINANCAS_DATA_DIR";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocationError {
    /// O sistema não informou a pasta de dados do usuário.
    NoDataDirectory,
    /// A pasta não pôde ser criada ou lida.
    Io,
}

impl fmt::Display for LocationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDataDirectory => f.write_str("pasta de dados do usuário desconhecida"),
            Self::Io => f.write_str("não foi possível preparar a pasta do banco"),
        }
    }
}

impl std::error::Error for LocationError {}

/// O caminho do banco e o nome do serviço no cofre que vai com ele.
pub struct DataLocation {
    database: PathBuf,
    keychain_service: String,
}

impl DataLocation {
    pub fn database(&self) -> &Path {
        &self.database
    }

    pub fn keychain_service(&self) -> &str {
        &self.keychain_service
    }
}

/// A pasta de dados local do usuário, ou a de `FINANCAS_DATA_DIR`.
pub fn data_location() -> Result<DataLocation, LocationError> {
    let base = match std::env::var_os(DATA_DIR_VARIABLE) {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => directories::BaseDirs::new()
            .ok_or(LocationError::NoDataDirectory)?
            .data_local_dir()
            .to_path_buf(),
    };
    data_location_in(&base)
}

/// Cria `<base>/financas` (0700 no Unix) e devolve o banco dentro dela.
pub fn data_location_in(base: &Path) -> Result<DataLocation, LocationError> {
    let folder = base.join(FOLDER);
    create_private_dir(&folder)?;
    // O banco ainda pode não existir: canoniza a pasta e junta o nome.
    let database = folder
        .canonicalize()
        .map_err(|_| LocationError::Io)?
        .join(FILE);
    let keychain_service = keychain_service(&database);
    Ok(DataLocation {
        database,
        keychain_service,
    })
}

fn create_private_dir(folder: &Path) -> Result<(), LocationError> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(folder).map_err(|_| LocationError::Io)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))
            .map_err(|_| LocationError::Io)?;
    }
    Ok(())
}

/// `financas:` e os 16 primeiros dígitos hexadecimais do SHA-256 do
/// caminho. Formato congelado: mudá-lo faz o app pedir o código (UI3).
pub fn keychain_service(database: &Path) -> String {
    let digest = Sha256::digest(database.as_os_str().as_encoded_bytes());
    let mut name = String::from(SERVICE_PREFIX);
    for byte in digest.iter().take(8) {
        name.push_str(&format!("{byte:02x}"));
    }
    name
}
