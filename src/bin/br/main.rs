mod brew;

use brew::PkgItem;
use cliclack::{input, intro, log, multiselect, outro, select, spinner};
use std::io;

fn main() {
	if let Err(err) = run() {
		// Esc / Ctrl+C returns ErrorKind::Interrupted
		if err.kind() != io::ErrorKind::Interrupted {
			eprintln!("\x1b[38;5;196mError: {err}\x1b[0m");
		}
	}
}

fn run() -> io::Result<()> {
	intro("brew-tui")?;

	let commands = [
		(
			"update",
			"update",
			"Fetch newest version of brew and packages",
		),
		(
			"upgrade",
			"upgrade",
			"Upgrade outdated packages (formulae & casks)",
		),
		("install", "install", "Install a formula"),
		("install --cask", "install --cask", "Install a cask"),
		(
			"uninstall",
			"uninstall",
			"Uninstall a package (formulae & casks)",
		),
		("search", "search", "Search and install packages"),
		("list", "list", "List installed packages"),
		("outdated", "outdated", "List outdated packages"),
		("pin", "pin", "Pin formulae to their current version"),
		("unpin", "unpin", "Unpin formulae"),
		(
			"autoremove --dry-run",
			"autoremove --dry-run",
			"Show what autoremove would do",
		),
		("autoremove", "autoremove", "Remove unused dependencies"),
		(
			"cleanup --dry-run",
			"cleanup --dry-run",
			"Show what cleanup would free",
		),
		("cleanup", "cleanup", "Remove old versions and cache"),
	];

	let selected = select("Select a brew command (type to filter)")
		.items(&commands)
		.filter_mode()
		.max_rows(14)
		.interact()?;

	match selected {
		"update"
		| "list"
		| "outdated"
		| "autoremove"
		| "autoremove --dry-run"
		| "cleanup"
		| "cleanup --dry-run" => {
			outro(format!("Running: brew {selected}"))?;
			let args: Vec<&str> = selected.split_whitespace().collect();
			brew::run_passthrough(&args)?;
		}

		"install" | "install --cask" => {
			let raw: String = input(format!("brew {selected}"))
				.placeholder("Space-separated package names")
				.required(false)
				.interact()?;
			let names: Vec<&str> = raw.split_whitespace().collect();
			if names.is_empty() {
				return Ok(());
			}
			outro(format!("Running: brew {selected} {}", names.join(" ")))?;
			let mut args: Vec<&str> = selected.split_whitespace().collect();
			args.extend(names);
			brew::run_passthrough(&args)?;
		}

		"search" => {
			let query: String = input("Enter package name")
				.placeholder("e.g. ripgrep, firefox")
				.required(false)
				.interact()?;
			let query = query.trim();
			if query.is_empty() {
				return Ok(());
			}

			let sp = spinner();
			sp.start("Searching Homebrew...");
			let results = brew::search_packages(query);
			sp.clear();

			if results.is_empty() {
				outro("No results found.")?;
				return Ok(());
			}

			let targets = pick_packages(
				"Select to install (space: toggle, type: filter)",
				&results,
				true,
			)?;
			outro("Running brew install...")?;
			run_for_packages("install", &targets)?;
		}

		"uninstall" => {
			let sp = spinner();
			sp.start("Loading installed packages...");
			let installed = brew::installed_packages();
			sp.clear();

			if installed.is_empty() {
				outro("No packages installed.")?;
				return Ok(());
			}

			let targets = pick_packages(
				"Select to uninstall (space: toggle, type: filter)",
				&installed,
				true,
			)?;
			outro("Running brew uninstall...")?;
			run_for_packages("uninstall", &targets)?;
		}

		"pin" | "unpin" => {
			let sp = spinner();
			sp.start("Loading installed formulae...");
			let formulae = brew::run_lines(&["list", "--formula"]);
			sp.clear();

			if formulae.is_empty() {
				outro("No formulae installed.")?;
				return Ok(());
			}

			let items: Vec<(String, &str, &str)> = formulae
				.iter()
				.map(|f| (f.clone(), f.as_str(), ""))
				.collect();

			let chosen = multiselect(format!(
				"Select formulae to {selected} (space: toggle, type: filter)"
			))
			.items(&items)
			.filter_mode()
			.max_rows(15)
			.interact()?;

			outro(format!("Running: brew {selected}"))?;
			let mut args = vec![selected];
			args.extend(chosen.iter().map(String::as_str));
			brew::run_passthrough(&args)?;
		}

		"upgrade" => {
			let sp = spinner();
			sp.start("Checking outdated packages...");
			let outdated = brew::outdated_packages();
			sp.clear();

			if outdated.is_empty() {
				outro("Everything is up to date.")?;
				return Ok(());
			}

			let targets = pick_packages(
				"Select to upgrade (space: toggle, enter with none = upgrade all)",
				&outdated,
				false,
			)?;

			if targets.is_empty() {
				outro("Running: brew upgrade")?;
				brew::run_passthrough(&["upgrade"])?;
			} else {
				outro("Running brew upgrade...")?;
				run_for_packages("upgrade", &targets)?;
			}
		}

		_ => log::warning("Unknown command")?,
	}

	Ok(())
}

fn pick_packages(title: &str, items: &[PkgItem], required: bool) -> io::Result<Vec<PkgItem>> {
	let opts: Vec<(PkgItem, String, String)> = items
		.iter()
		.map(|p| {
			let mut badge = if p.version.is_empty() {
				format!("({})", p.kind)
			} else {
				format!("({} {})", p.kind, p.version)
			};
			if p.installed {
				badge.push_str(" [installed]");
			}
			let hint = format!("{badge} {}", p.desc).trim().to_owned();
			(p.clone(), p.name.clone(), hint)
		})
		.collect();

	multiselect(title)
		.items(&opts)
		.filter_mode()
		.required(required)
		.max_rows(15)
		.interact()
}

fn run_for_packages(verb: &str, targets: &[PkgItem]) -> io::Result<()> {
	let formulae: Vec<&str> = targets
		.iter()
		.filter(|p| p.kind == "formula")
		.map(|p| p.name.as_str())
		.collect();
	let casks: Vec<&str> = targets
		.iter()
		.filter(|p| p.kind == "cask")
		.map(|p| p.name.as_str())
		.collect();

	if !formulae.is_empty() {
		let mut args = vec![verb];
		args.extend(formulae);
		brew::run_passthrough(&args)?;
	}
	if !casks.is_empty() {
		let mut args = vec![verb, "--cask"];
		args.extend(casks);
		brew::run_passthrough(&args)?;
	}
	Ok(())
}
