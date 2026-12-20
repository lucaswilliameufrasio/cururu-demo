use std::fs;
use std::io::Write;
use std::path::Path;

/// Files larger than this are skipped by the export.
const MAX_FILE_BYTES: u64 = 1024 * 1024;

pub struct Page {
    pub number: usize,
    pub size: usize,
}

impl Page {
    pub fn parse(number: Option<&String>, size: Option<&String>) -> Result<Self, String> {
        let number = number.map_or(Ok(0), |n| n.parse().map_err(|_| format!("invalid page: {n}")))?;
        let size = size.map_or(Ok(50), |s| s.parse().map_err(|_| format!("invalid page size: {s}")))?;
        if size == 0 {
            return Err("page size must be positive".into());
        }
        Ok(Self { number, size })
    }
}

/// Exports one page of the files in `dir` as CSV rows `name,lines,first_line`.
pub fn export_csv(dir: &Path, page: &Page, out: &Path) -> Result<usize, String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map_err(|e| format!("cannot list {}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();

    let start = page.number * page.size;
    let selected: Vec<&String> = names.iter().skip(start).take(page.size).collect();

    let mut file = fs::File::create(out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;
    writeln!(file, "name,lines,first_line").map_err(|e| e.to_string())?;

    let mut written = 0;
    for name in selected {
        let path = dir.join(name);
        let size = fs::metadata(&path).map_err(|e| e.to_string())?.len();
        if size > MAX_FILE_BYTES {
            continue;
        }
        let text = fs::read_to_string(&path).map_err(|e| format!("cannot read {name}: {e}"))?;
        let lines = text.lines().count();
        let first = text.lines().next().unwrap_or("");
        writeln!(file, "{},{},{}", csv_field(name), lines, csv_field(first)).map_err(|e| e.to_string())?;
        written += 1;
    }
    Ok(written)
}

fn csv_field(value: &str) -> String {
    if value.contains(',') || value.contains('\n') {
        format!("\"{value}\"")
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("cururu-demo-export-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn exports_files_in_name_order() {
        let dir = temp_dir("order");
        fs::write(dir.join("b.txt"), "second\nx").unwrap();
        fs::write(dir.join("a.txt"), "first").unwrap();
        let out = dir.join("out.csv");
        let page = Page::parse(None, None).unwrap();
        assert_eq!(export_csv(&dir, &page, &out).unwrap(), 2);
        let csv = fs::read_to_string(out).unwrap();
        assert_eq!(csv, "name,lines,first_line\na.txt,1,first\nb.txt,2,second\n");
    }

    #[test]
    fn fields_with_commas_are_quoted() {
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field("plain"), "plain");
    }

    #[test]
    fn zero_page_size_is_rejected() {
        assert!(Page::parse(None, Some(&"0".to_string())).is_err());
    }
}
