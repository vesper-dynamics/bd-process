//! Thin command adapter. Discovery and argument errors never sample procfs.
#[cfg(feature = "tui")]
mod tui;
use bd_cli::{Action, Format, Operation, OptionSpec, Policy, Program, Range, Request};
use bd_process::{Report, Sort, list};
use bd_search::Query;
use std::{fmt::Write, io, process::ExitCode};

const CLI: Program = Program {
    name: "bdprocess",
    version: env!("CARGO_PKG_VERSION"),
    about: "Inspect visible Linux processes without reading command arguments",
    operations: &[
        Operation {
            name: "list",
            about: "List a bounded sample of processes",
            effect: "read",
            options: &[
                OptionSpec {
                    name: "sort",
                    help: "Order by PID, name or descending RSS",
                    choices: &["pid", "memory", "name"],
                    default: Some("pid"),
                },
                OptionSpec {
                    name: "limit",
                    help: "Maximum rows",
                    choices: &[],
                    default: Some("20"),
                },
                OptionSpec {
                    name: "filter",
                    help: "Match the kernel name with a bd-search expression",
                    choices: &[],
                    default: None,
                },
            ],
        },
        #[cfg(feature = "tui")]
        Operation {
            name: "tui",
            about: "Browse a live read-only process table (/ filter, ? keys, q quit)",
            effect: "read",
            options: &[
                OptionSpec {
                    name: "sort",
                    help: "Initial snapshot order",
                    choices: &["memory", "pid", "name"],
                    default: Some("memory"),
                },
                OptionSpec {
                    name: "filter",
                    help: "Filter sampled kernel names",
                    choices: &[],
                    default: None,
                },
                OptionSpec {
                    name: "theme",
                    help: "Initial display theme",
                    choices: bd_theme::Theme::NAMES,
                    default: Some("vesper"),
                },
                OptionSpec {
                    name: "interval",
                    help: "Refresh interval in milliseconds",
                    choices: &[],
                    default: Some("2000"),
                },
            ],
        },
    ],
};

const POLICIES: &[Policy] = &[
    Policy {
        operation: "list",
        interactive: false,
        switches: &[],
        ranges: &[Range {
            name: "limit",
            min: 1,
            max: 4096,
        }],
    },
    #[cfg(feature = "tui")]
    Policy {
        operation: "tui",
        interactive: true,
        switches: &[bd_cli::Switch {
            name: "paused",
            help: "Start with a frozen snapshot",
        }],
        ranges: &[Range {
            name: "interval",
            min: 250,
            max: 60000,
        }],
    },
];

fn plain(report: &Report) -> String {
    let mut out = String::from("PID\tRSS_KiB\tTHREADS\tNAME\n");
    for row in &report.rows {
        let rss = row.rss_kib.map_or_else(|| "-".into(), |n| n.to_string());
        let _ = writeln!(out, "{}\t{rss}\t{}\t{}", row.pid, row.threads, row.name);
    }
    out
}

fn run(req: Request) -> Result<String, (u8, String)> {
    let sort = match req.values["sort"].as_str() {
        "pid" => Sort::Pid,
        "memory" => Sort::Memory,
        "name" => Sort::Name,
        _ => return Err((2, "invalid sort field".into())),
    };
    #[cfg(feature = "tui")]
    if req.operation == "tui" {
        return tui::run(&req, sort).map(|()| String::new());
    }
    let limit = req.values["limit"]
        .parse::<usize>()
        .ok()
        .filter(|n| (1..=4096).contains(n))
        .ok_or_else(|| (2, "limit must be 1–4096".into()))?;
    let filter = Query::parse(req.values.get("filter").map_or("", String::as_str))
        .map_err(|e| (2, e.into()))?;
    let report = list(&filter, sort, limit).map_err(|e| (1, e.to_string()))?;
    match req.format {
        Format::Json => serde_json::to_string(&report)
            .map(|json| format!("{json}\n"))
            .map_err(|e| (1, e.to_string())),
        Format::Plain => {
            if report.skipped > 0 {
                eprintln!("bdprocess: {} process records unavailable", report.skipped);
            }
            Ok(plain(&report))
        }
        format => {
            let rows = report
                .rows
                .iter()
                .map(serde_json::to_value)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| (1, e.to_string()))?;
            if report.skipped > 0 {
                eprintln!("bdprocess: {} process records unavailable", report.skipped);
            }
            OUTPUT.render(&rows, format).map_err(|e| (1, e.0))
        }
    }
}

const OUTPUT: bd_cli::Records = bd_cli::Records {
    raw: "pid",
    columns: &[
        bd_cli::Column {
            key: "pid",
            kind: "integer",
            nullable: false,
            sensitive: true,
            description: "PID in the current namespace",
        },
        bd_cli::Column {
            key: "name",
            kind: "string",
            nullable: false,
            sensitive: true,
            description: "Kernel name, no arguments",
        },
        bd_cli::Column {
            key: "threads",
            kind: "integer",
            nullable: false,
            sensitive: false,
            description: "Thread count",
        },
        bd_cli::Column {
            key: "rss_kib",
            kind: "integer",
            nullable: true,
            sensitive: false,
            description: "Resident KiB if available",
        },
    ],
};

fn main() -> ExitCode {
    let catalog = bd_cli::Catalog {
        contract: CLI.with_policies(POLICIES),
        records: &OUTPUT,
        examples: &[
            "bdprocess list --sort memory --format table",
            "bdprocess list --filter '^sys' --format jsonl",
            #[cfg(feature = "tui")]
            "bdprocess tui --paused",
        ],
    };
    let result = match catalog.parse(std::env::args_os()) {
        Err(e) => Err((2, e.0)),
        Ok(Action::Display(text)) => Ok(text),
        Ok(Action::Run(request)) => run(request),
    };
    match result {
        Ok(text) => match bd_cli::output(io::stdout().lock(), &text) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("bdprocess: {e}");
                ExitCode::FAILURE
            }
        },
        Err((status, message)) => {
            eprintln!("bdprocess: {}", message.trim_end());
            status.into()
        }
    }
}
