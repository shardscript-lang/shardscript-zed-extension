use zed_extension_api::{
    self as zed, settings::LspSettings, Command, Extension, LanguageServerId, Os, Result, Worktree,
};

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

        // 1. Check if user configured lsp binary settings in settings.json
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
                        return Ok(Command {
                            command: path,
                            args: with_stdio(user_args),
                            env: user_env,
                        });
                    }
                }
            }
        }

        // 2. Search PATH and known user/system installation directories
        if let Some(binary) = find_server_binary(worktree) {
            return Ok(Command {
                command: binary,
                args: with_stdio(user_args),
                env: user_env,
            });
        }

        Err(
            "Could not find the ShardScript language server (`ss-lsp` / `shardscript-lsp`) on PATH or in standard installation directories. Install it or set `lsp.shardscript-lsp.binary.path` in Zed settings.json."
                .to_string(),
        )
    }
}

zed::register_extension!(ShardScriptExtension);

#[cfg(test)]
mod tests {
    use super::*;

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
