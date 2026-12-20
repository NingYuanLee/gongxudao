//! 在当前用户的安装记录和已知目录中找命令行。只匹配发布入口，不启动桌面程序或解释批处理。
use super::provider::{valid, Provider};
use crate::wide;
use std::{
    env,
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS},
    System::Registry::*,
};

struct Family {
    id: &'static str,
    title: &'static str,
    bins: &'static str,
    scripts: &'static str,
}
const FAMILIES: &[Family] = &[
    Family {
        id: "dsh",
        title: "DeepSeek Harness",
        bins: "dsh",
        scripts: "@deepseek-ai/dsh/lib/bin.js",
    },
    Family {
        id: "workbuddy",
        title: "WorkBuddy",
        bins: "workbuddy",
        scripts: "",
    },
    Family {
        id: "codebuddy",
        title: "CodeBuddy CLI",
        bins: "codebuddy cbc codebuddy-code",
        scripts: "@tencent-ai/codebuddy-code/bin/codebuddy",
    },
    Family {
        id: "mcode",
        title: "MiniMax Code",
        bins: "mcode",
        scripts: "@minimax-ai/code/cli.js",
    },
    Family {
        id: "bailian",
        title: "阿里云百炼",
        bins: "bailian bl",
        scripts: "bailian-cli/dist/bailian.mjs",
    },
    Family {
        id: "kimi",
        title: "Kimi Code",
        bins: "kimi",
        scripts: "@moonshot-ai/kimi-code/dist/main.mjs",
    },
    Family {
        id: "qwen",
        title: "Qwen Code",
        bins: "qwen",
        scripts: "@qwen-code/qwen-code/cli-entry.js @qwen-code/qwen-code/dist/cli.js",
    },
    Family {
        id: "qoder",
        title: "Qoder CLI",
        bins: "qodercli qoder",
        scripts: "@qoder-ai/qodercli/bundle/qodercli.js @qoder-ai/qodercli/bundle/qoder-npm-dispatcher.cjs",
    },
    Family {
        id: "trae",
        title: "TRAE CLI",
        bins: "traecli",
        scripts: "",
    },
];

pub(super) const DSH_JS: &str =
    r"resources\app.asar\dsh\node_modules\@deepseek-ai\dsh-desktop-host\lib\cli.js";
pub(super) fn dsh_bundle(root: &Path) -> bool {
    root.join(r"resources\app.asar").is_file()
        && root.join(r"resources\runtime\cli\bin\dsh.cmd").is_file()
}
fn local(p: &Path) -> bool {
    p.is_absolute() && !p.to_string_lossy().starts_with(r"\\")
}
fn push(v: &mut Vec<PathBuf>, p: PathBuf) {
    if local(&p)
        && !v
            .iter()
            .any(|a| a.as_os_str().eq_ignore_ascii_case(p.as_os_str()))
    {
        v.push(p);
    }
}

fn registry_text(root: HKEY, key: &[u16], field: &str) -> Option<OsString> {
    let mut buf = [0u16; 2048];
    let mut n = size_of_val(&buf) as u32;
    let status = unsafe {
        RegGetValueW(
            root,
            key.as_ptr(),
            wide(field).as_ptr(),
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut n,
        )
    };
    if status != ERROR_SUCCESS || n <= 2 || n as usize > size_of_val(&buf) {
        return None;
    }
    let last = buf.iter().position(|&c| c == 0)?;
    Some(OsString::from_wide(&buf[..last]))
}
fn roots() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for (key, sub) in [
        ("LOCALAPPDATA", "Programs"),
        ("ProgramFiles", ""),
        ("ProgramFiles(x86)", ""),
    ] {
        if let Some(root) = env::var_os(key) {
            for app in ["DeepSeek Harness", "WorkBuddy", "MiniMax Code"] {
                push(&mut dirs, PathBuf::from(&root).join(sub).join(app))
            }
        }
    }
    // 安装器可把应用放到别的磁盘。仅处理匹配产品名称的安装路径，不运行卸载命令。
    const BASE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let mut key = null_mut();
        unsafe {
            if RegOpenKeyExW(
                hive,
                wide(BASE).as_ptr(),
                0,
                KEY_ENUMERATE_SUB_KEYS | KEY_QUERY_VALUE,
                &mut key,
            ) != ERROR_SUCCESS
            {
                continue;
            }
            for i in 0..4096 {
                let mut child = [0u16; 260];
                let mut n = child.len() as u32;
                let err = RegEnumKeyExW(
                    key,
                    i,
                    child.as_mut_ptr(),
                    &mut n,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                );
                if err == ERROR_NO_MORE_ITEMS {
                    break;
                }
                if err != ERROR_SUCCESS {
                    continue;
                }
                let Some(name) = registry_text(key, &child, "DisplayName") else {
                    continue;
                };
                let name = name.to_string_lossy();
                if !["DeepSeek Harness", "WorkBuddy", "MiniMax Code"]
                    .iter()
                    .any(|title| {
                        name == *title
                            || name
                                .strip_prefix(title)
                                .is_some_and(|tail| tail.starts_with(' '))
                    })
                {
                    continue;
                }
                if let Some(p) = registry_text(key, &child, "InstallLocation") {
                    push(&mut dirs, p.into())
                }
                if let Some(p) = registry_text(key, &child, "DisplayIcon") {
                    let value = p.to_string_lossy();
                    let icon = value
                        .rsplit_once(',')
                        .filter(|(_, n)| n.trim().parse::<i32>().is_ok())
                        .map_or(value.as_ref(), |(v, _)| v);
                    if let Some(folder) = Path::new(icon.trim_matches('"')).parent() {
                        push(&mut dirs, folder.into())
                    }
                }
            }
            RegCloseKey(key);
        }
    }
    dirs
}

fn versions(base: &Path) -> Vec<PathBuf> {
    let mut choices = Vec::new();
    if let Ok(children) = std::fs::read_dir(base) {
        for entry in children.flatten() {
            let v = entry.file_name();
            let v = v.to_string_lossy();
            let Some(parts) = v
                .split(['.', '-'])
                .map(|s| s.parse::<u32>().ok())
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            if parts.len() < 2 || !entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            choices.push((parts, entry.path()))
        }
    }
    choices.sort_unstable_by(|a, b| b.cmp(a));
    choices.into_iter().map(|(_, p)| p).collect()
}
fn workbuddy_node() -> Option<PathBuf> {
    let base =
        PathBuf::from(env::var_os("USERPROFILE")?).join(r".workbuddy\binaries\node\versions");
    if !local(&base) {
        return None;
    }
    versions(&base)
        .into_iter()
        .map(|p| p.join("node.exe"))
        .find(|p| valid(p))
}

impl Family {
    fn provider(&self, exe: PathBuf, script: Option<PathBuf>, launcher: bool) -> Provider {
        Provider {
            id: self.id,
            name: self.title,
            images: self.id == "mcode" && !launcher,
            exe,
            script,
            launcher,
        }
    }
    fn cli(&self, dirs: &[PathBuf], node: Option<&PathBuf>) -> Option<Provider> {
        // WorkBuddy.exe 是桌面主程序，bl.exe 名称不唯一。二者均不能当作通用命令直接传入要求。
        if self.id == "workbuddy" {
            return None;
        }
        for d in dirs {
            for stem in self.bins.split_ascii_whitespace() {
                let native = d.join(format!("{stem}.exe"));
                if stem != "bl" && valid(&native) && !d.join(r"resources\app.asar").is_file() {
                    return Some(self.provider(native, None, false));
                }
                if self.scripts.is_empty()
                    || !(d.join(format!("{stem}.cmd")).is_file()
                        || d.join(format!("{stem}.ps1")).is_file())
                {
                    continue;
                }
                let runtime = d.join("node.exe");
                let Some(exe) = valid(&runtime).then_some(&runtime).or(node) else {
                    continue;
                };
                let modules = d.join("node_modules");
                for entry in self.scripts.split_ascii_whitespace() {
                    let script = modules.join(entry);
                    if script.is_file() {
                        return Some(self.provider(exe.clone(), Some(script), false));
                    }
                }
            }
        }
        None
    }
    fn desktop(&self, apps: &[PathBuf], node: Option<&PathBuf>) -> Option<Provider> {
        let leaf = match self.id {
            "dsh" => "DeepSeek Harness.exe",
            "workbuddy" => "WorkBuddy.exe",
            "mcode" => "MiniMax Code.exe",
            _ => return None,
        };
        let mut fallback = None;
        for app in apps {
            let desktop = app.join(leaf);
            if !valid(&desktop) {
                continue;
            }
            if self.id == "dsh" && dsh_bundle(app) {
                return Some(self.provider(desktop, Some(app.join(DSH_JS)), false));
            }
            if self.id == "workbuddy" {
                let mut installs = versions(&app.join("versions"));
                installs.push(app.clone());
                for current in installs {
                    let cli = current.join(r"resources\app.asar.unpacked\cli");
                    // 桌面套件的 bin/codebuddy 可能指向不存在的完整版。优先使用同批 lite-wb 入口。
                    if !cli.join("package.json").is_file() {
                        continue;
                    }
                    let entry = cli.join(r"dist\codebuddy-lite-wb.mjs");
                    let script = if entry.is_file() {
                        entry
                    } else if cli.join(r"dist\codebuddy.js").is_file()
                        && cli.join(r"bin\codebuddy").is_file()
                    {
                        cli.join(r"bin\codebuddy")
                    } else {
                        continue;
                    };
                    if let Some(exe) = node {
                        return Some(self.provider(exe.clone(), Some(script), false));
                    }
                }
            }
            fallback = Some(self.provider(desktop, None, true));
        }
        fallback
    }
}

pub(super) fn extend(result: &mut Vec<Provider>, dirs: &[PathBuf]) {
    let mut apps = roots();
    for d in dirs {
        if d.ends_with(r"resources\runtime\cli\bin") {
            if let Some(dir) = d.ancestors().nth(4) {
                push(&mut apps, dir.into())
            }
        }
    }
    let node = dirs
        .iter()
        .map(|path| path.join("node.exe"))
        .find(|p| valid(p));
    let wb_node = workbuddy_node();
    for family in FAMILIES {
        let runtime = if family.id == "workbuddy" {
            wb_node.as_ref().or(node.as_ref())
        } else {
            node.as_ref()
        };
        if let Some(p) = family
            .cli(dirs, runtime)
            .or_else(|| family.desktop(&apps, runtime))
        {
            result.push(p)
        }
    }
}

pub(crate) fn short(id: &str) -> Option<&'static str> {
    FAMILIES.iter().find(|f| f.id == id).map(|f| match f.id {
        "dsh" => "DSH",
        "codebuddy" => "CodeBuddy",
        "mcode" => "MiniMax",
        "bailian" => "百炼",
        "kimi" => "Kimi",
        "qwen" => "Qwen",
        "qoder" => "Qoder",
        "trae" => "TRAE",
        _ => f.title,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn place(root: &Path, leaf: &str) -> PathBuf {
        let p = root.join(leaf);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, b"fixture - do not execute").unwrap();
        p
    }
    fn family(id: &str) -> &'static Family {
        FAMILIES.iter().find(|p| p.id == id).unwrap()
    }
    #[test]
    fn bundled_agents_resolve_actual_entrypoints_and_separate_desktop_only() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("自选路径 (apps)");
        let desk = place(&base, "DeepSeek Harness.exe");
        let apps = [base.clone()];
        assert!(family("dsh").desktop(&apps, None).unwrap().launcher);
        place(&base, r"resources\runtime\cli\bin\dsh.cmd");
        place(&base, r"resources\app.asar");
        let dsh = family("dsh").desktop(&apps, None).unwrap();
        assert!(!dsh.launcher);
        let cmd = dsh.command(tmp.path(), false).unwrap();
        assert_eq!(cmd.get_program(), desk);
        assert_eq!(cmd.get_args().nth(1).unwrap(), base.join(DSH_JS));
        assert!(cmd
            .get_envs()
            .any(|(k, v)| k == "ELECTRON_RUN_AS_NODE" && v.is_some_and(|s| s == "1")));
        assert_eq!(cmd.get_args().last().unwrap(), "-");
        place(&base, "WorkBuddy.exe");
        let node = place(&base, "node.exe");
        for version in ["5.9.99", "5.12.3", "5.13.10", "5.13.2", "5.20.1"] {
            let dir = base
                .join("versions")
                .join(version)
                .join(r"resources\app.asar.unpacked\cli");
            place(&dir, "package.json");
            if version != "5.20.1" {
                place(&dir, r"dist\codebuddy-lite-wb.mjs");
            }
        }
        assert!(family("workbuddy").desktop(&apps, None).unwrap().launcher);
        let p = family("workbuddy").desktop(&apps, Some(&node)).unwrap();
        assert!(p
            .script
            .as_ref()
            .unwrap()
            .components()
            .any(|c| c.as_os_str() == "5.13.10"));
        place(&base, "MiniMax Code.exe");
        place(&base, "mcode-tools.cmd");
        let mini = family("mcode").desktop(&apps, Some(&node)).unwrap();
        assert!(mini.launcher && mini.label().contains("mcode"));
        assert!(mini.command(&base, false).is_err());
        assert!(family("mcode").cli(&apps, Some(&node)).is_none());
    }
    #[test]
    fn known_cli_shims_need_real_packages_and_do_not_run_shells() {
        for f in FAMILIES {
            let temp = tempfile::tempdir().unwrap();
            let dir = temp.path().join("cli 包");
            let dirs = [dir.clone()];
            let exe = place(&dir, "node.exe");
            let alias = f.bins.split_ascii_whitespace().last().unwrap();
            place(&dir, &format!("{alias}.cmd"));
            assert!(f.cli(&dirs, Some(&exe)).is_none());
            let p = if !f.scripts.is_empty() {
                let expected = place(
                    &dir.join("node_modules"),
                    f.scripts.split_ascii_whitespace().next().unwrap(),
                );
                let p = f.cli(&dirs, Some(&exe)).unwrap();
                assert_eq!(p.script.as_ref(), Some(&expected));
                p
            } else if f.id == "workbuddy" {
                f.provider(exe, None, false)
            } else {
                place(&dir, &format!("{alias}.exe"));
                f.cli(&dirs, None).unwrap()
            };
            let cmd = p.command(&dir, false).unwrap();
            assert!(cmd.get_program().to_string_lossy().ends_with(".exe"));
            assert!(!cmd
                .get_args()
                .any(|s| s.to_string_lossy().contains("screen.png")));
            assert_eq!(p.command(&dir, true).is_ok(), p.images);
            assert!(short(p.id).is_some());
        }
    }
    #[test]
    #[ignore = "本机只读入口检查，不启动任何代理，不读取账户和密钥"]
    fn provider_locations() {
        let then = std::time::Instant::now();
        let temp = tempfile::tempdir().unwrap();
        let inventory = crate::services::agent::detect();
        eprintln!("检测耗时 {:?}", then.elapsed());
        let mut ids = std::collections::HashSet::new();
        for p in &inventory {
            eprintln!(
                "{} {} {}",
                p.id,
                p.label(),
                if p.launcher {
                    "桌面或启动器"
                } else if p.script.is_some() {
                    "配套 CLI"
                } else {
                    "独立 CLI"
                }
            );
            assert!(ids.insert(p.id));
            assert_eq!(p.command(temp.path(), false).is_ok(), !p.launcher);
        }
    }
}
