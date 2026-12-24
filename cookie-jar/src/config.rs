use anyhow::Result;
use base64::{engine::general_purpose, Engine as _};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// On-disk config. encrypted_private_key is stored as base64 so the JSON
/// is human-readable (not an array of integers).
#[derive(Serialize, Deserialize, Debug)]
pub struct Config {
    pub public_key: String,
    /// Base64-encoded age-encrypted private key (password-wrapped).
    pub encrypted_private_key_b64: String,
}

impl Config {
    pub fn encrypted_private_key_bytes(&self) -> Result<Vec<u8>> {
        Ok(general_purpose::STANDARD.decode(&self.encrypted_private_key_b64)?)
    }
}

pub fn get_config_dir() -> Result<PathBuf> {
    if let Ok(home) = std::env::var("COOKIE_JAR_HOME") {
        if !home.trim().is_empty() {
            return Ok(PathBuf::from(home));
        }
    }
    let proj_dirs = ProjectDirs::from("com", "rubait", "CookieJar")
        .ok_or_else(|| anyhow::anyhow!("Could not determine project directories"))?;
    Ok(proj_dirs.config_dir().to_path_buf())
}

pub fn get_db_path() -> Result<PathBuf> {
    let config_dir = get_config_dir()?;
    Ok(config_dir.join("jar.db"))
}

fn get_config_path() -> Result<PathBuf> {
    let config_dir = get_config_dir()?;
    Ok(config_dir.join("config.json"))
}

pub fn set_private_permissions(path: &std::path::Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

pub fn save_config(public_key: String, encrypted_private_key: Vec<u8>) -> Result<()> {
    let config = Config {
        public_key,
        encrypted_private_key_b64: general_purpose::STANDARD.encode(&encrypted_private_key),
    };

    let config_path = get_config_path()?;
    if let Some(parent) = config_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&config_path, serde_json::to_string_pretty(&config)?)?;
    set_private_permissions(&config_path)?;
    Ok(())
}

pub fn load_config() -> Result<Config> {
    let config_path = get_config_path()?;
    if !config_path.exists() {
        anyhow::bail!(
            "Cookie Jar not initialized. Run `cookie-jar init` first."
        );
    }
    let json = fs::read_to_string(config_path)?;
    Ok(serde_json::from_str(&json)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard};

    // COOKIE_JAR_HOME is process-wide, so the tests that set it run one at a time.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    // Dummy values only: not a real age key or encrypted identity.
    const DUMMY_PUBLIC_KEY: &str = "age1dummypublickeyfortestsonly";

    struct TempHome {
        dir: PathBuf,
        _guard: MutexGuard<'static, ()>,
    }

    impl TempHome {
        fn new(name: &str) -> Self {
            let guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let dir = std::env::temp_dir().join(format!(
                "cookie-jar-config-test-{}-{}",
                name,
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            std::env::set_var("COOKIE_JAR_HOME", &dir);
            TempHome { dir, _guard: guard }
        }
    }

    impl Drop for TempHome {
        fn drop(&mut self) {
            std::env::remove_var("COOKIE_JAR_HOME");
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn dummy_config(bytes: &[u8]) -> Config {
        Config {
            public_key: DUMMY_PUBLIC_KEY.to_string(),
            encrypted_private_key_b64: general_purpose::STANDARD.encode(bytes),
        }
    }

    #[test]
    fn config_json_round_trip_keeps_both_fields() {
        let config = dummy_config(b"dummy encrypted bytes");
        let json = serde_json::to_string(&config).unwrap();
        let back: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(back.public_key, config.public_key);
        assert_eq!(
            back.encrypted_private_key_b64,
            config.encrypted_private_key_b64
        );
    }

    #[test]
    fn config_json_stores_the_key_as_base64_text() {
        let json = serde_json::to_value(dummy_config(&[0, 1, 2, 255])).unwrap();
        assert_eq!(json["encrypted_private_key_b64"], "AAEC/w==");
        assert_eq!(json["public_key"], DUMMY_PUBLIC_KEY);
    }

    #[test]
    fn encrypted_private_key_bytes_decodes_what_was_encoded() {
        for bytes in [&b""[..], b"dummy", &[0, 159, 146, 150, 255]] {
            assert_eq!(
                dummy_config(bytes).encrypted_private_key_bytes().unwrap(),
                bytes
            );
        }
    }

    #[test]
    fn invalid_base64_is_an_error_not_a_panic() {
        for bad in ["not base64!", "AAE", "AA=A", "\u{e9}t\u{e9}"] {
            let config = Config {
                public_key: DUMMY_PUBLIC_KEY.to_string(),
                encrypted_private_key_b64: bad.to_string(),
            };
            assert!(
                config.encrypted_private_key_bytes().is_err(),
                "{bad:?} decoded"
            );
        }
    }

    #[test]
    fn save_then_load_gives_back_the_same_key_bytes() {
        let home = TempHome::new("round-trip");
        let bytes = vec![0u8, 1, 2, 200, 255, b'\n'];
        save_config(DUMMY_PUBLIC_KEY.to_string(), bytes.clone()).unwrap();
        let loaded = load_config().unwrap();
        assert_eq!(loaded.public_key, DUMMY_PUBLIC_KEY);
        assert_eq!(loaded.encrypted_private_key_bytes().unwrap(), bytes);
        assert!(home.dir.join("config.json").is_file());
    }

    #[cfg(unix)]
    #[test]
    fn saved_config_is_private_to_the_owner() {
        use std::os::unix::fs::PermissionsExt;
        let home = TempHome::new("mode");
        save_config(DUMMY_PUBLIC_KEY.to_string(), b"dummy".to_vec()).unwrap();
        let mode = fs::metadata(home.dir.join("config.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn load_without_init_says_to_run_init() {
        let _home = TempHome::new("missing");
        let err = load_config().unwrap_err().to_string();
        assert!(err.contains("cookie-jar init"), "{err}");
    }

    #[test]
    fn paths_live_under_cookie_jar_home() {
        let home = TempHome::new("paths");
        assert_eq!(get_config_dir().unwrap(), home.dir);
        assert_eq!(get_db_path().unwrap(), home.dir.join("jar.db"));
        assert_eq!(get_config_path().unwrap(), home.dir.join("config.json"));
    }

    #[test]
    fn blank_cookie_jar_home_falls_back_to_the_project_dir() {
        let _home = TempHome::new("blank");
        std::env::set_var("COOKIE_JAR_HOME", "  ");
        // Only the path is computed; nothing is created or read there.
        let db = get_db_path().unwrap();
        assert_eq!(db.file_name().unwrap(), "jar.db");
        assert_ne!(db.parent().unwrap(), std::path::Path::new("  "));
        assert!(db.parent().unwrap().is_absolute());
    }
}
