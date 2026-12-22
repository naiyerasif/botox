use serde::Deserialize;
use std::collections::HashSet;
use std::io;
use std::process::{Command, Stdio};
use std::thread;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PkgItem {
	pub name: String,
	pub kind: &'static str, // "formula" or "cask"
	pub version: String,
	pub installed: bool,
	pub desc: String,
}

#[derive(Deserialize)]
struct BrewInfoResp {
	#[serde(default)]
	formulae: Vec<FormulaInfo>,
	#[serde(default)]
	casks: Vec<CaskInfo>,
}

#[derive(Deserialize)]
struct FormulaInfo {
	name: String,
	#[serde(default)]
	desc: String,
	versions: FormulaVersions,
}

#[derive(Deserialize)]
struct FormulaVersions {
	#[serde(default)]
	stable: Option<String>,
}

#[derive(Deserialize)]
struct CaskInfo {
	token: String,
	#[serde(default)]
	desc: String,
	#[serde(default)]
	version: String,
}

#[derive(Deserialize)]
struct BrewOutdatedResp {
	#[serde(default)]
	formulae: Vec<OutdatedEntry>,
	#[serde(default)]
	casks: Vec<OutdatedEntry>,
}

#[derive(Deserialize)]
struct OutdatedEntry {
	name: String,
	#[serde(default)]
	installed_versions: Vec<String>,
	#[serde(default)]
	current_version: String,
}

/// Runs `brew` with full interactive terminal passthrough.
pub fn run_passthrough(args: &[&str]) -> io::Result<()> {
	Command::new("brew")
		.args(args)
		.stdin(Stdio::inherit())
		.stdout(Stdio::inherit())
		.stderr(Stdio::inherit())
		.status()?;
	Ok(())
}

pub fn run_lines(args: &[&str]) -> Vec<String> {
	let Ok(out) = Command::new("brew").args(args).output() else {
		return Vec::new();
	};
	if !out.status.success() {
		return Vec::new();
	}
	String::from_utf8_lossy(&out.stdout)
		.lines()
		.map(str::trim)
		.filter(|l| !l.is_empty())
		.map(ToOwned::to_owned)
		.collect()
}

pub fn search_packages(pkg: &str) -> Vec<PkgItem> {
	let (mut f_names, mut c_names, f_installed, c_installed) = thread::scope(|s| {
		let t1 = s.spawn(|| run_lines(&["search", "--formula", pkg]));
		let t2 = s.spawn(|| run_lines(&["search", "--cask", pkg]));
		let t3 = s.spawn(|| run_lines(&["list", "--formula"]));
		let t4 = s.spawn(|| run_lines(&["list", "--cask"]));
		(
			t1.join().unwrap_or_default(),
			t2.join().unwrap_or_default(),
			t3.join().unwrap_or_default(),
			t4.join().unwrap_or_default(),
		)
	});

	f_names.truncate(30);
	c_names.truncate(30);

	let f_set: HashSet<String> = f_installed.into_iter().collect();
	let c_set: HashSet<String> = c_installed.into_iter().collect();

	let (mut formulae, casks) = thread::scope(|s| {
		let t1 = s.spawn(|| {
			if f_names.is_empty() {
				return Vec::new();
			}
			let mut args = vec!["info", "--json=v2", "--formula"];
			args.extend(f_names.iter().map(String::as_str));
			let Ok(out) = Command::new("brew").args(&args).output() else {
				return Vec::new();
			};
			let Ok(resp) = serde_json::from_slice::<BrewInfoResp>(&out.stdout) else {
				return Vec::new();
			};
			resp
				.formulae
				.into_iter()
				.map(|f| {
					let installed = f_set.contains(&f.name);
					let version = f
						.versions
						.stable
						.filter(|v| !v.is_empty())
						.unwrap_or_else(|| "-".into());
					PkgItem {
						name: f.name,
						kind: "formula",
						version,
						installed,
						desc: f.desc,
					}
				})
				.collect()
		});

		let t2 = s.spawn(|| {
			if c_names.is_empty() {
				return Vec::new();
			}
			let mut args = vec!["info", "--json=v2", "--cask"];
			args.extend(c_names.iter().map(String::as_str));
			let Ok(out) = Command::new("brew").args(&args).output() else {
				return Vec::new();
			};
			let Ok(resp) = serde_json::from_slice::<BrewInfoResp>(&out.stdout) else {
				return Vec::new();
			};
			resp
				.casks
				.into_iter()
				.map(|c| {
					let installed = c_set.contains(&c.token);
					let version = if c.version.is_empty() {
						"-".into()
					} else {
						c.version
					};
					PkgItem {
						name: c.token,
						kind: "cask",
						version,
						installed,
						desc: c.desc,
					}
				})
				.collect()
		});

		(t1.join().unwrap_or_default(), t2.join().unwrap_or_default())
	});

	formulae.extend(casks);
	formulae
}

pub fn installed_packages() -> Vec<PkgItem> {
	let (f_list, c_list) = thread::scope(|s| {
		let t1 = s.spawn(|| run_lines(&["list", "--formula"]));
		let t2 = s.spawn(|| run_lines(&["list", "--cask"]));
		(t1.join().unwrap_or_default(), t2.join().unwrap_or_default())
	});

	let mut results = Vec::with_capacity(f_list.len() + c_list.len());
	for name in f_list {
		results.push(PkgItem {
			name,
			kind: "formula",
			version: String::new(),
			installed: true,
			desc: String::new(),
		});
	}
	for name in c_list {
		results.push(PkgItem {
			name,
			kind: "cask",
			version: String::new(),
			installed: true,
			desc: String::new(),
		});
	}
	results
}

pub fn outdated_packages() -> Vec<PkgItem> {
	let Ok(out) = Command::new("brew").args(["outdated", "--json"]).output() else {
		return Vec::new();
	};
	let Ok(resp) = serde_json::from_slice::<BrewOutdatedResp>(&out.stdout) else {
		return Vec::new();
	};

	let mut results = Vec::new();
	for f in resp.formulae {
		results.push(PkgItem {
			name: f.name,
			kind: "formula",
			version: format!(
				"{} -> {}",
				f.installed_versions.join(", "),
				f.current_version
			),
			installed: true,
			desc: String::new(),
		});
	}
	for c in resp.casks {
		results.push(PkgItem {
			name: c.name,
			kind: "cask",
			version: format!(
				"{} -> {}",
				c.installed_versions.join(", "),
				c.current_version
			),
			installed: true,
			desc: String::new(),
		});
	}
	results
}

fn strip_ansi(s: &str) -> String {
	let mut out = String::with_capacity(s.len());
	let mut chars = s.chars().peekable();
	while let Some(c) = chars.next() {
		if c == '\x1b' && chars.peek() == Some(&'[') {
			chars.next();
			for ch in chars.by_ref() {
				if ch.is_ascii_alphabetic() {
					break;
				}
			}
		} else {
			out.push(c);
		}
	}
	out
}

fn parse_update_outdated(output: &str) -> Vec<PkgItem> {
	let clean = strip_ansi(output);
	let mut section: Option<&str> = None;
	let mut items = Vec::new();

	for raw_line in clean.lines() {
		let line = raw_line.trim();
		if let Some(header) = line.strip_prefix("==>") {
			let header = header.trim();
			section = if header.starts_with("Outdated Formulae") {
				Some("formula")
			} else if header.starts_with("Outdated Casks") {
				Some("cask")
			} else {
				None
			};
			continue;
		}

		if line.is_empty() || line.starts_with("You have ") {
			section = None;
			continue;
		}

		if let Some(kind) = section {
			// Homebrew prints space-separated names on lines under each heading.
			for name in line.split_whitespace() {
				items.push(PkgItem {
					name: name.to_string(),
					kind,
					version: String::new(),
					installed: true,
					desc: String::new(),
				});
			}
		}
	}

	items
}

/// Runs `brew update`, returns (combined_output, outdated_from_update_output).
pub fn run_update_with_outdated() -> io::Result<(String, Vec<PkgItem>)> {
	let out = Command::new("brew").arg("update").output()?;
	let mut combined = String::from_utf8_lossy(&out.stdout).into_owned();
	if !out.stderr.is_empty() {
		if !combined.is_empty() && !combined.ends_with('\n') {
			combined.push('\n');
		}
		combined.push_str(&String::from_utf8_lossy(&out.stderr));
	}
	let items = parse_update_outdated(&combined);
	Ok((combined, items))
}
