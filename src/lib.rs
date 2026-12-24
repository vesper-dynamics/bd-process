//! Read-only Linux process inspection. One bounded status file per PID.
//! Never read command arguments, environments, open files or executable targets.
#![deny(missing_docs)]

use bd_search::Query;
use serde::Serialize;
use std::{
    cmp::Reverse,
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

/// A single sample. A PID alone cannot identify a process across samples.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Process {
    /// Process identifier in the current PID namespace.
    pub pid: u32,
    /// Kernel name with control and bidi formatting characters neutralized.
    pub name: String,
    /// Resident memory in KiB. Some processes have no address space.
    pub rss_kib: Option<u64>,
    /// Number of threads reported in the same status file.
    pub threads: u32,
}

/// Stable display ordering. Ties are always broken by ascending PID.
#[derive(Clone, Copy)]
pub enum Sort {
    /// Ascending PID.
    Pid,
    /// Descending resident memory, unavailable values last.
    Memory,
    /// Ascending case-sensitive process name.
    Name,
}

impl Sort {
    /// Compare two sampled processes using the same tie breaks as `list`.
    pub fn compare(self, a: &Process, b: &Process) -> std::cmp::Ordering {
        match self {
            Sort::Pid => a.pid.cmp(&b.pid),
            Sort::Memory => (Reverse(a.rss_kib), a.pid).cmp(&(Reverse(b.rss_kib), b.pid)),
            Sort::Name => (&a.name, a.pid).cmp(&(&b.name, b.pid)),
        }
    }
}

/// A bounded view with explicit coverage of the visible procfs namespace.
#[derive(Debug, Serialize)]
pub struct Report {
    /// Count of unreadable, malformed or vanished records.
    pub skipped: usize,
    /// Number of valid records tested against the filter.
    pub examined: usize,
    /// Count before applying the result limit.
    pub matched: usize,
    /// Rows in the requested order.
    pub rows: Vec<Process>,
}

fn parse(pid: u32, text: &str) -> Option<Process> {
    let field = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key))
            .map(str::trim)
    };
    if field("Pid:")?.parse::<u32>().ok()? != pid {
        return None;
    }
    let name = field("Name:")?
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
                '�'
            } else {
                c
            }
        })
        .collect();
    let threads = field("Threads:")?.parse().ok()?;
    let rss_kib = match field("VmRSS:") {
        None => None,
        Some(rss) => Some(rss.strip_suffix(" kB")?.trim().parse().ok()?),
    };
    Some(Process {
        pid,
        name,
        threads,
        rss_kib,
    })
}

fn read(pid: u32, directory: &Path) -> Option<Process> {
    const MAX: u64 = 65536;
    let mut bytes = Vec::new();
    File::open(directory.join("status"))
        .ok()?
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX {
        return None;
    }
    parse(pid, &String::from_utf8_lossy(&bytes))
}

/// Read processes visible to this caller, retaining at most 4096 rows.
/// The snapshot spans time. Disappearing processes increment the skipped count.
pub fn list(filter: &Query, sort: Sort, limit: usize) -> io::Result<Report> {
    collect(Path::new("/proc"), filter, sort, limit)
}

fn collect(root: &Path, filter: &Query, sort: Sort, limit: usize) -> io::Result<Report> {
    if !(1..=4096).contains(&limit) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "limit must be 1–4096",
        ));
    }
    let mut report = Report {
        skipped: 0,
        examined: 0,
        matched: 0,
        rows: Vec::new(),
    };
    let order = |a: &Process, b: &Process| sort.compare(a, b);

    for entry in fs::read_dir(root)? {
        let Ok(entry) = entry else {
            report.skipped += 1;
            continue;
        };
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let Some(row) = read(pid, &entry.path()) else {
            report.skipped += 1;
            continue;
        };
        report.examined += 1;
        if filter.find(&row.name).is_none() {
            continue;
        }
        report.matched += 1;
        // Trim in batches to bound memory without shifting every retained row.
        report.rows.push(row);
        if report.rows.len() == limit * 2 {
            report.rows.select_nth_unstable_by(limit, order);
            report.rows.truncate(limit);
        }
    }
    if report.examined == 0 {
        return Err(io::Error::other("no readable process records"));
    }
    report.rows.sort_unstable_by(order);
    report.rows.truncate(limit);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_memory_is_distinct_from_zero_and_controls_are_neutralized() {
        let status = "Name:\tunsafe\x1b[2J\nPid: 9\nThreads: 1\n";
        let row = parse(9, status).unwrap();
        assert_eq!(row.name, "unsafe�[2J");
        assert_eq!(row.rss_kib, None);
        assert!(parse(8, status).is_none());
        assert!(parse(9, &format!("{status}VmRSS: 3 MB")).is_none());
        assert_eq!(
            parse(9, &format!("{status}VmRSS: 0 kB")).unwrap().rss_kib,
            Some(0)
        );
    }
}

#[test]
fn churn_and_batch_trimming_preserve_counts_and_order() {
    let root = tempfile::tempdir().unwrap();
    for pid in 1..=32 {
        let directory = root.path().join(pid.to_string());
        fs::create_dir(&directory).unwrap();
        // The last process disappears after the PID directory is discovered.
        if pid != 32 {
            let record = format!(
                "Name: sample\nPid: {pid}\nThreads: 1\nVmRSS: {} kB\n",
                pid % 3
            );
            fs::write(directory.join("status"), record).unwrap();
        }
    }

    let report = collect(root.path(), &Query::parse("").unwrap(), Sort::Memory, 3).unwrap();
    assert_eq!(
        (report.examined, report.matched, report.skipped),
        (31, 31, 1)
    );
    let ids: Vec<_> = report.rows.iter().map(|row| row.pid).collect();
    assert_eq!(ids, [2, 5, 8]);
}
