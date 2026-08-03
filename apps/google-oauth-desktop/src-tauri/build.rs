use std::path::PathBuf;

fn main() {
    let env_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../.env");

    println!("cargo:rerun-if-changed={}", env_path.display());
    println!("cargo:rerun-if-env-changed=GOOGLE_OAUTH_CLIENT_ID");
    println!("cargo:rerun-if-env-changed=GOOGLE_OAUTH_CLIENT_SECRET");

    let mut file_client_id = None;
    let mut file_client_secret = None;
    if env_path.exists() {
        for entry in
            dotenvy::from_path_iter(&env_path).expect("failed to read the project .env file")
        {
            let (key, value) = entry.expect("failed to parse the project .env file");
            match key.as_str() {
                "GOOGLE_OAUTH_CLIENT_ID" => file_client_id = Some(value),
                "GOOGLE_OAUTH_CLIENT_SECRET" => file_client_secret = Some(value),
                _ => {}
            }
        }
    }

    if let Some(client_id) = file_client_id.or_else(|| std::env::var("GOOGLE_OAUTH_CLIENT_ID").ok())
    {
        assert!(
            client_id.ends_with(".apps.googleusercontent.com")
                && client_id
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || ".-_".contains(character)),
            "GOOGLE_OAUTH_CLIENT_ID has an invalid format"
        );
        println!("cargo:rustc-env=GOOGLE_OAUTH_CLIENT_ID={client_id}");
    }

    if let Some(client_secret) =
        file_client_secret.or_else(|| std::env::var("GOOGLE_OAUTH_CLIENT_SECRET").ok())
    {
        assert!(
            (16..=128).contains(&client_secret.len())
                && client_secret
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || ".-_".contains(character)),
            "GOOGLE_OAUTH_CLIENT_SECRET has an invalid format"
        );
        println!("cargo:rustc-env=GOOGLE_OAUTH_CLIENT_SECRET={client_secret}");
    }

    tauri_build::build()
}
