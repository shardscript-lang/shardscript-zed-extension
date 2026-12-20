use std::path::Path;
use zed_extension_api::{
    self as zed, settings::LspSettings, Architecture, Command, DownloadedFileType, Extension,
    GithubReleaseAsset, GithubReleaseOptions, LanguageServerId, LanguageServerInstallationStatus, Os,
    Result, Worktree,
};

/// Directories (relative to the extension's working directory) for the
/// automatically installed components.
const SERVER_INSTALL_DIR: &str = "server";
const TOOLCHAIN_INSTALL_DIR: &str = "toolchain";

/// Server releases are published with stable, tag-less asset names.
const SERVER_RELEASE_BASE_URL: &str =
    "https://github.com/shardscript-lang/shardscript-lsp/releases/latest/download";

/// The toolchain releases ship the interpreter, `libShardScript` and the
/// framework libraries in `system/`.
const TOOLCHAIN_RELEASE_REPO: &str = "shardscript-lang/ShardScript";

/// Environment variables that may point at an existing toolchain. The value
/// may be the interpreter, its `bin` directory, or the toolchain root.
const TOOLCHAIN_ENV_VARS: &[&str] = &[
    "SHARDSCRIPT",
    "SSPATH",
    "SHARDSCRIPTPATH",
    "SHARDSCRIPT_PATH",
];

/// The ShardScript LSP only speaks LSP once it is told which transport to use
/// (`--stdio` or `--port=<port>`); with no mode argument it prints usage and
/// exits. Zed always talks over stdio, so make sure that flag is present unless
/// the user asked for a different transport.
fn with_stdio(mut args: Vec<String>) -> Vec<String> {
    let has_transport = args
        .iter()
        .any(|arg| arg == "--stdio" || arg == "--port" || arg.starts_with("--port="));
    if !has_transport {
        args.push("--stdio".to_string());
    }
    args
}

fn env_var<'a>(env: &'a [(String, String)], name: &str, case_insensitive: bool) -> Option<&'a str> {
    env.iter()
        .find(|(k, v)| {
            !v.is_empty()
                && if case_insensitive {
                    k.eq_ignore_ascii_case(name)
                } else {
                    k == name
                }
        })
        .map(|(_, v)| v.as_str())
}

fn join_path(dir: &str, name: &str, sep: char) -> String {
    let trimmed = dir.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        format!("{sep}{name}")
    } else {
        format!("{trimmed}{sep}{name}")
    }
}

fn push_candidates(candidates: &mut Vec<String>, dir: &str, names: &[&str], sep: char) {
    if dir.is_empty() {
        return;
    }
    for name in names {
        let candidate = join_path(dir, name, sep);
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }
}

fn path_binary_names(os: Os) -> &'static [&'static str] {
    match os {
        Os::Windows => &[
            "ss-lsp.exe",
            "ss-lsp",
            "shardscript-lsp.exe",
            "shardscript-lsp",
        ],
        Os::Linux | Os::Mac => &["ss-lsp", "shardscript-lsp"],
    }
}

/// Builds candidate binary paths across standard user and system installation
/// directories for Windows, Linux, and macOS (never searching inside build trees).
fn known_binary_candidates(os: Os, env: &[(String, String)]) -> Vec<String> {
    let mut candidates = Vec::new();

    match os {
        Os::Windows => {
            const DEDICATED_EXES: &[&str] = &["ss-lsp.exe", "shardscript-lsp.exe", "lsp.exe"];
            const SHARED_EXES: &[&str] = &["ss-lsp.exe", "shardscript-lsp.exe"];
            let sep = '\\';

            if let Some(local_app_data) = env_var(env, "LOCALAPPDATA", true) {
                push_candidates(
                    &mut candidates,
                    &join_path(local_app_data, "ShardScript\\bin", sep),
                    DEDICATED_EXES,
                    sep,
                );
                push_candidates(
                    &mut candidates,
                    &join_path(local_app_data, "ShardScript", sep),
                    DEDICATED_EXES,
                    sep,
                );
                push_candidates(
                    &mut candidates,
                    &join_path(local_app_data, "Programs\\ShardScript\\bin", sep),
                    DEDICATED_EXES,
                    sep,
                );
                push_candidates(
                    &mut candidates,
                    &join_path(local_app_data, "Programs\\ShardScript", sep),
                    DEDICATED_EXES,
                    sep,
                );
            }

            if let Some(user_profile) = env_var(env, "USERPROFILE", true) {
                push_candidates(
                    &mut candidates,
                    &join_path(user_profile, ".shardscript\\bin", sep),
                    DEDICATED_EXES,
                    sep,
                );
                push_candidates(
                    &mut candidates,
                    &join_path(user_profile, ".shardscript", sep),
                    DEDICATED_EXES,
                    sep,
                );
                push_candidates(
                    &mut candidates,
                    &join_path(user_profile, ".local\\bin", sep),
                    SHARED_EXES,
                    sep,
                );
                push_candidates(
                    &mut candidates,
                    &join_path(user_profile, "bin", sep),
                    SHARED_EXES,
                    sep,
                );
                push_candidates(
                    &mut candidates,
                    &join_path(user_profile, "scoop\\shims", sep),
                    SHARED_EXES,
                    sep,
                );
            }

            let program_files = env_var(env, "ProgramFiles", true).unwrap_or("C:\\Program Files");
            push_candidates(
                &mut candidates,
                &join_path(program_files, "ShardScript\\bin", sep),
                DEDICATED_EXES,
                sep,
            );
            push_candidates(
                &mut candidates,
                &join_path(program_files, "ShardScript", sep),
                DEDICATED_EXES,
                sep,
            );

            let program_files_x86 =
                env_var(env, "ProgramFiles(x86)", true).unwrap_or("C:\\Program Files (x86)");
            push_candidates(
                &mut candidates,
                &join_path(program_files_x86, "ShardScript\\bin", sep),
                DEDICATED_EXES,
                sep,
            );
            push_candidates(
                &mut candidates,
                &join_path(program_files_x86, "ShardScript", sep),
                DEDICATED_EXES,
                sep,
            );

            let program_data = env_var(env, "ProgramData", true).unwrap_or("C:\\ProgramData");
            push_candidates(
                &mut candidates,
                &join_path(program_data, "ShardScript\\bin", sep),
                DEDICATED_EXES,
                sep,
            );
            push_candidates(
                &mut candidates,
                &join_path(program_data, "ShardScript", sep),
                DEDICATED_EXES,
                sep,
            );
            push_candidates(
                &mut candidates,
                &join_path(program_data, "chocolatey\\bin", sep),
                SHARED_EXES,
                sep,
            );
        }
        Os::Linux | Os::Mac => {
            const DEDICATED_EXES: &[&str] = &["ss-lsp", "shardscript-lsp", "lsp"];
            const SHARED_EXES: &[&str] = &["ss-lsp", "shardscript-lsp"];
            let sep = '/';

            if let Some(home) = env_var(env, "HOME", false) {
                push_candidates(
                    &mut candidates,
                    &join_path(home, ".shardscript/bin", sep),
                    DEDICATED_EXES,
                    sep,
                );
                push_candidates(
                    &mut candidates,
                    &join_path(home, ".shardscript", sep),
                    DEDICATED_EXES,
                    sep,
                );
                push_candidates(
                    &mut candidates,
                    &join_path(home, ".local/bin", sep),
                    SHARED_EXES,
                    sep,
                );
                push_candidates(
                    &mut candidates,
                    &join_path(home, "bin", sep),
                    SHARED_EXES,
                    sep,
                );
            }

            if let Some(xdg_data_home) = env_var(env, "XDG_DATA_HOME", false) {
                push_candidates(
                    &mut candidates,
                    &join_path(xdg_data_home, "shardscript/bin", sep),
                    DEDICATED_EXES,
                    sep,
                );
            } else if let Some(home) = env_var(env, "HOME", false) {
                push_candidates(
                    &mut candidates,
                    &join_path(home, ".local/share/shardscript/bin", sep),
                    DEDICATED_EXES,
                    sep,
                );
            }

            push_candidates(&mut candidates, "/usr/local/bin", SHARED_EXES, sep);
            push_candidates(&mut candidates, "/usr/bin", SHARED_EXES, sep);
            push_candidates(&mut candidates, "/opt/shardscript/bin", DEDICATED_EXES, sep);
            push_candidates(&mut candidates, "/opt/shardscript", DEDICATED_EXES, sep);
            push_candidates(
                &mut candidates,
                "/usr/local/share/shardscript/bin",
                DEDICATED_EXES,
                sep,
            );

            if os == Os::Linux {
                push_candidates(&mut candidates, "/snap/bin", SHARED_EXES, sep);
            } else {
                push_candidates(&mut candidates, "/opt/homebrew/bin", SHARED_EXES, sep);
                push_candidates(
                    &mut candidates,
                    "/opt/homebrew/opt/shardscript/bin",
                    DEDICATED_EXES,
                    sep,
                );
                push_candidates(
                    &mut candidates,
                    "/usr/local/opt/shardscript/bin",
                    DEDICATED_EXES,
                    sep,
                );
            }
        }
    }

    candidates
}

fn find_server_binary(worktree: &Worktree) -> Option<String> {
    let (os, _) = zed::current_platform();

    // Look on PATH first
    for name in path_binary_names(os) {
        if let Some(binary) = worktree.which(name) {
            return Some(binary);
        }
    }

    // Probe known install directories for the current platform
    let env = worktree.shell_env();
    for candidate in known_binary_candidates(os, &env) {
        if let Some(binary) = worktree.which(&candidate) {
            return Some(binary);
        }
    }

    None
}

fn release_asset(os: Os, arch: Architecture) -> Option<(&'static str, DownloadedFileType)> {
    match (os, arch) {
        (Os::Windows, Architecture::X8664) => {
            Some(("shardscript-lsp-win-x64-release.zip", DownloadedFileType::Zip))
        }
        (Os::Linux, Architecture::X8664) => Some((
            "shardscript-lsp-linux-x64-release.zip",
            DownloadedFileType::Zip,
        )),
        (Os::Linux, Architecture::Aarch64) => Some((
            "shardscript-lsp-linux-arm64-release.zip",
            DownloadedFileType::Zip,
        )),
        (Os::Mac, Architecture::Aarch64) => Some((
            "shardscript-lsp-darwin-arm64-release.zip",
            DownloadedFileType::Zip,
        )),
        (Os::Mac, Architecture::X8664) => {
            Some(("shardscript-lsp-darwin-x64-release.zip", DownloadedFileType::Zip))
        }
        _ => None,
    }
}

fn find_binary(root: &str, names: &[&str]) -> Option<String> {
    let mut stack = vec![root.to_string()];

    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(path) = path.to_str() {
                    stack.push(path.to_string());
                }
            } else if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                if names.iter().any(|candidate| *candidate == name) {
                    return Some(path.to_string_lossy().into_owned());
                }
            }
        }
    }

    None
}

fn interpreter_names(os: Os) -> &'static [&'static str] {
    match os {
        Os::Windows => &["shard.exe", "shard", "ShardScript.Interpreter.exe"],
        Os::Linux | Os::Mac => &["shard", "ShardScript.Interpreter"],
    }
}

fn core_lib_name(os: Os) -> &'static str {
    match os {
        Os::Windows => "libShardScript.dll",
        Os::Mac => "libShardScript.dylib",
        Os::Linux => "libShardScript.so",
    }
}

fn has_core_lib_beside(binary: &str, os: Os) -> bool {
    Path::new(binary)
        .parent()
        .map(|dir| dir.join(core_lib_name(os)).is_file())
        .unwrap_or(false)
}

struct Toolchain {
    bin_dir: String,
    /// Path to the interpreter; kept for script-running integrations.
    #[allow(dead_code)]
    interpreter: String,
}

fn expand_home(value: &str, env: &[(String, String)]) -> String {
    let home = env_var(env, "HOME", false).or_else(|| env_var(env, "USERPROFILE", true));

    if value == "~" {
        return home.unwrap_or(value).to_string();
    }

    if let Some(rest) = value.strip_prefix("~/").or_else(|| value.strip_prefix("~\\")) {
        if let Some(home) = home {
            return format!("{home}/{rest}");
        }
    }

    value.to_string()
}

fn toolchain_from_dir(value: &str, env: &[(String, String)], os: Os) -> Option<Toolchain> {
    let expanded = expand_home(value.trim(), env);
    if expanded.is_empty() {
        return None;
    }

    let path = Path::new(&expanded);
    let names = interpreter_names(os);

    if path.is_file() {
        if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
            if names.iter().any(|candidate| *candidate == name) {
                return Some(Toolchain {
                    bin_dir: path.parent()?.to_string_lossy().into_owned(),
                    interpreter: expanded.clone(),
                });
            }
        }
    }

    for dir in [path.to_path_buf(), path.join("bin")] {
        for name in names {
            let interpreter = dir.join(name);
            if interpreter.is_file() {
                return Some(Toolchain {
                    bin_dir: dir.to_string_lossy().into_owned(),
                    interpreter: interpreter.to_string_lossy().into_owned(),
                });
            }
        }
    }

    None
}

fn toolchain_from_env(env: &[(String, String)], os: Os) -> Option<Toolchain> {
    for name in TOOLCHAIN_ENV_VARS {
        let case_insensitive = os == Os::Windows;
        if let Some(value) = env_var(env, *name, case_insensitive) {
            if let Some(toolchain) = toolchain_from_dir(value, env, os) {
                return Some(toolchain);
            }
        }
    }

    None
}

fn managed_toolchain(os: Os) -> Option<Toolchain> {
    let interpreter = find_binary(TOOLCHAIN_INSTALL_DIR, interpreter_names(os))?;
    if !has_core_lib_beside(&interpreter, os) {
        return None;
    }

    let bin_dir = Path::new(&interpreter)
        .parent()
        .map(|parent| parent.to_string_lossy().into_owned())
        .unwrap_or_default();

    Some(Toolchain { bin_dir, interpreter })
}

fn find_toolchain(worktree: &Worktree, os: Os) -> Option<Toolchain> {
    let env = worktree.shell_env();
    toolchain_from_env(&env, os).or_else(|| managed_toolchain(os))
}

fn select_toolchain_asset<'a>(
    os: Os,
    arch: Architecture,
    assets: &'a [GithubReleaseAsset],
) -> Option<(&'a GithubReleaseAsset, DownloadedFileType)> {
    let patterns: &[&str] = match (os, arch) {
        (Os::Windows, Architecture::X8664) => &["-windows-x64-msvc.zip", "-windows-x64-itanium.zip"],
        (Os::Linux, Architecture::X8664) => &["-linux-x64-itanium.tar.gz", "-linux-x64-"],
        _ => return None,
    };

    for pattern in patterns {
        for asset in assets {
            if asset.name.contains(pattern) {
                let file_type = if asset.name.ends_with(".zip") {
                    DownloadedFileType::Zip
                } else {
                    DownloadedFileType::GzipTar
                };
                return Some((asset, file_type));
            }
        }
    }

    None
}

/// Downloads the ShardScript toolchain (interpreter + core library + system
/// libraries) into the extension's working directory.
fn install_toolchain(
    language_server_id: &LanguageServerId,
    os: Os,
    arch: Architecture,
) -> Result<Toolchain> {
    zed::set_language_server_installation_status(
        language_server_id,
        &LanguageServerInstallationStatus::Downloading,
    );

    let result: Result<Toolchain> = (|| {
        let release = zed::latest_github_release(
            TOOLCHAIN_RELEASE_REPO,
            GithubReleaseOptions {
                require_assets: true,
                pre_release: false,
            },
        )
        .map_err(|error| format!("failed to query {TOOLCHAIN_RELEASE_REPO} releases: {error}"))?;

        let (asset, file_type) = select_toolchain_asset(os, arch, &release.assets).ok_or_else(|| {
            "no ShardScript toolchain archive is available for this platform".to_string()
        })?;

        if Path::new(TOOLCHAIN_INSTALL_DIR).exists() {
            std::fs::remove_dir_all(TOOLCHAIN_INSTALL_DIR)
                .map_err(|error| format!("failed to clear {TOOLCHAIN_INSTALL_DIR}: {error}"))?;
        }
        std::fs::create_dir_all(TOOLCHAIN_INSTALL_DIR)
            .map_err(|error| format!("failed to create {TOOLCHAIN_INSTALL_DIR}: {error}"))?;

        zed::download_file(&asset.download_url, TOOLCHAIN_INSTALL_DIR, file_type)
            .map_err(|error| format!("failed to download {}: {error}", asset.name))?;

        let interpreter = find_binary(TOOLCHAIN_INSTALL_DIR, interpreter_names(os)).ok_or_else(
            || format!("downloaded {} but could not find the interpreter inside it", asset.name),
        )?;

        if !has_core_lib_beside(&interpreter, os) {
            return Err(format!(
                "downloaded {} but {} is missing next to the interpreter",
                asset.name,
                core_lib_name(os)
            ));
        }

        zed::make_file_executable(&interpreter)
            .map_err(|error| format!("failed to make {interpreter} executable: {error}"))?;

        let bin_dir = Path::new(&interpreter)
            .parent()
            .map(|parent| parent.to_string_lossy().into_owned())
            .unwrap_or_default();

        Ok(Toolchain {
            bin_dir,
            interpreter,
        })
    })();

    match result {
        Ok(toolchain) => {
            zed::set_language_server_installation_status(
                language_server_id,
                &LanguageServerInstallationStatus::None,
            );
            Ok(toolchain)
        }
        Err(error) => {
            let message = format!(
                "{error}. Install the ShardScript toolchain manually or set one of \
                 SHARDSCRIPT, SSPATH, SHARDSCRIPTPATH, SHARDSCRIPT_PATH to its bin directory."
            );
            zed::set_language_server_installation_status(
                language_server_id,
                &LanguageServerInstallationStatus::Failed(message.clone()),
            );
            Err(message)
        }
    }
}

/// Downloads the language server release archive into the extension's working
/// directory and returns the path to the server binary.
fn install_server(
    language_server_id: &LanguageServerId,
    os: Os,
    arch: Architecture,
) -> Result<String> {
    let Some((asset, file_type)) = release_asset(os, arch) else {
        let message =
            "No prebuilt ShardScript language server is available for this platform. \
             Install it manually, set `lsp.shardscript-lsp.binary.path`, or set one of \
             SHARDSCRIPT, SSPATH, SHARDSCRIPTPATH, SHARDSCRIPT_PATH."
                .to_string();
        zed::set_language_server_installation_status(
            language_server_id,
            &LanguageServerInstallationStatus::Failed(message.clone()),
        );
        return Err(message);
    };

    let url = format!("{SERVER_RELEASE_BASE_URL}/{asset}");

    zed::set_language_server_installation_status(
        language_server_id,
        &LanguageServerInstallationStatus::Downloading,
    );

    let result: Result<String> = (|| {
        if Path::new(SERVER_INSTALL_DIR).exists() {
            std::fs::remove_dir_all(SERVER_INSTALL_DIR)
                .map_err(|error| format!("failed to clear {SERVER_INSTALL_DIR}: {error}"))?;
        }
        std::fs::create_dir_all(SERVER_INSTALL_DIR)
            .map_err(|error| format!("failed to create {SERVER_INSTALL_DIR}: {error}"))?;

        zed::download_file(&url, SERVER_INSTALL_DIR, file_type)
            .map_err(|error| format!("failed to download {url}: {error}"))?;

        let binary = find_binary(SERVER_INSTALL_DIR, path_binary_names(os)).ok_or_else(|| {
            format!("downloaded {asset} but could not find the language server binary inside it")
        })?;

        zed::make_file_executable(&binary)
            .map_err(|error| format!("failed to make {binary} executable: {error}"))?;

        Ok(binary)
    })();

    match result {
        Ok(binary) => {
            zed::set_language_server_installation_status(
                language_server_id,
                &LanguageServerInstallationStatus::None,
            );
            Ok(binary)
        }
        Err(error) => {
            let message = format!(
                "{error}. Install the ShardScript language server manually or set \
                 `lsp.shardscript-lsp.binary.path` in Zed settings.json."
            );
            zed::set_language_server_installation_status(
                language_server_id,
                &LanguageServerInstallationStatus::Failed(message.clone()),
            );
            Err(message)
        }
    }
}

fn set_env(env: &mut Vec<(String, String)>, key: &str, value: String, case_insensitive: bool) {
    env.retain(|(existing, _)| {
        if case_insensitive {
            !existing.eq_ignore_ascii_case(key)
        } else {
            existing != key
        }
    });
    env.push((key.to_string(), value));
}

fn library_path_env(
    worktree: &Worktree,
    os: Os,
    server: &str,
    toolchain: &Toolchain,
) -> Option<(String, String)> {
    if has_core_lib_beside(server, os) {
        return None;
    }

    let key = match os {
        Os::Windows => "PATH",
        Os::Mac => "DYLD_LIBRARY_PATH",
        Os::Linux => "LD_LIBRARY_PATH",
    };
    let separator = if os == Os::Windows { ';' } else { ':' };

    let env = worktree.shell_env();
    let existing = env_var(&env, key, os == Os::Windows).unwrap_or("");
    let value = if existing.is_empty() {
        toolchain.bin_dir.clone()
    } else {
        format!("{}{separator}{existing}", toolchain.bin_dir)
    };

    Some((key.to_string(), value))
}

struct ShardScriptExtension;

impl Extension for ShardScriptExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Command> {
        if language_server_id.as_ref() != "shardscript-lsp" {
            return Err(format!("Unsupported language server: {language_server_id}"));
        }

        let mut user_args = Vec::new();
        let mut user_env = Vec::new();
        let mut configured_path: Option<String> = None;

        // 1. Read user settings.
        if let Ok(lsp_settings) = LspSettings::for_worktree(language_server_id.as_ref(), worktree) {
            if let Some(binary) = lsp_settings.binary {
                if let Some(args) = binary.arguments {
                    user_args = args;
                }
                if let Some(env) = binary.env {
                    user_env = env.into_iter().collect();
                }
                if let Some(path) = binary.path {
                    if !path.trim().is_empty() {
                        configured_path = Some(path);
                    }
                }
            }
        }

        let (os, arch) = zed::current_platform();

        // 2. Ensure the toolchain (interpreter + core library) is available.
        let toolchain = match find_toolchain(worktree, os) {
            Some(toolchain) => toolchain,
            None => install_toolchain(language_server_id, os, arch)?,
        };

        // 3. Resolve the language server.
        let server = match configured_path
            .or_else(|| find_binary(SERVER_INSTALL_DIR, path_binary_names(os)))
            .or_else(|| find_server_binary(worktree))
        {
            Some(server) => server,
            None => install_server(language_server_id, os, arch)?,
        };

        // 4. Point the server at the toolchain's core library when it isn't
        //    bundled next to the server binary.
        if let Some((key, value)) = library_path_env(worktree, os, &server, &toolchain) {
            set_env(&mut user_env, &key, value, os == Os::Windows);
        }

        Ok(Command {
            command: server,
            args: with_stdio(user_args),
            env: user_env,
        })
    }
}

zed::register_extension!(ShardScriptExtension);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_assets_cover_supported_platforms() {
        for (os, arch) in [
            (Os::Windows, Architecture::X8664),
            (Os::Linux, Architecture::X8664),
            (Os::Linux, Architecture::Aarch64),
            (Os::Mac, Architecture::X8664),
            (Os::Mac, Architecture::Aarch64),
        ] {
            let asset = release_asset(os, arch).expect("missing release asset");
            assert_eq!(asset.1, DownloadedFileType::Zip);
        }

        assert!(release_asset(Os::Windows, Architecture::Aarch64).is_none());
    }

    #[test]
    fn toolchain_assets_cover_supported_platforms() {
        let assets = vec![
            GithubReleaseAsset {
                name: "shardscript-v1-windows-x64-msvc.zip".to_string(),
                download_url: "https://example.invalid/msvc".to_string(),
            },
            GithubReleaseAsset {
                name: "shardscript-v1-windows-x64-itanium.zip".to_string(),
                download_url: "https://example.invalid/itanium".to_string(),
            },
            GithubReleaseAsset {
                name: "shardscript-v1-linux-x64-itanium.tar.gz".to_string(),
                download_url: "https://example.invalid/linux".to_string(),
            },
        ];

        let (asset, file_type) =
            select_toolchain_asset(Os::Windows, Architecture::X8664, &assets).expect("windows asset");
        assert!(asset.name.contains("msvc"));
        assert_eq!(file_type, DownloadedFileType::Zip);

        let (asset, file_type) =
            select_toolchain_asset(Os::Linux, Architecture::X8664, &assets).expect("linux asset");
        assert!(asset.name.ends_with(".tar.gz"));
        assert_eq!(file_type, DownloadedFileType::GzipTar);
    }

    #[test]
    fn toolchain_env_vars_are_unique() {
        let mut names = TOOLCHAIN_ENV_VARS.to_vec();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), TOOLCHAIN_ENV_VARS.len());
    }

    #[test]
    fn windows_candidates_cover_known_dirs_and_exclude_build() {
        let env = vec![
            (
                "LocalAppData".to_string(),
                "C:\\Users\\Alice\\AppData\\Local".to_string(),
            ),
            ("UserProfile".to_string(), "C:\\Users\\Alice".to_string()),
            ("ProgramFiles".to_string(), "C:\\Program Files".to_string()),
            (
                "ProgramFiles(x86)".to_string(),
                "C:\\Program Files (x86)".to_string(),
            ),
            ("ProgramData".to_string(), "C:\\ProgramData".to_string()),
        ];

        let candidates = known_binary_candidates(Os::Windows, &env);
        assert!(candidates.contains(
            &"C:\\Users\\Alice\\AppData\\Local\\ShardScript\\bin\\ss-lsp.exe".to_string()
        ));
        assert!(candidates.contains(&"C:\\Program Files\\ShardScript\\bin\\ss-lsp.exe".to_string()));
        assert!(candidates
            .contains(&"C:\\Users\\Alice\\.shardscript\\bin\\shardscript-lsp.exe".to_string()));
        assert!(candidates.contains(&"C:\\Users\\Alice\\scoop\\shims\\ss-lsp.exe".to_string()));
        assert!(!candidates
            .iter()
            .any(|p| p.to_ascii_lowercase().contains("\\build\\")));
        assert!(!candidates.contains(&"C:\\Users\\Alice\\scoop\\shims\\lsp.exe".to_string()));
    }

    #[test]
    fn linux_candidates_cover_known_dirs_and_exclude_build() {
        let env = vec![
            ("HOME".to_string(), "/home/alice".to_string()),
            (
                "XDG_DATA_HOME".to_string(),
                "/home/alice/.local/share".to_string(),
            ),
        ];

        let candidates = known_binary_candidates(Os::Linux, &env);
        assert!(candidates.contains(&"/home/alice/.shardscript/bin/ss-lsp".to_string()));
        assert!(candidates.contains(&"/home/alice/.local/bin/ss-lsp".to_string()));
        assert!(candidates.contains(&"/home/alice/.local/share/shardscript/bin/ss-lsp".to_string()));
        assert!(candidates.contains(&"/usr/local/bin/ss-lsp".to_string()));
        assert!(candidates.contains(&"/usr/bin/shardscript-lsp".to_string()));
        assert!(candidates.contains(&"/opt/shardscript/bin/ss-lsp".to_string()));
        assert!(!candidates.iter().any(|p| p.contains("/build/")));
        assert!(!candidates.contains(&"/usr/local/bin/lsp".to_string()));
    }
}
