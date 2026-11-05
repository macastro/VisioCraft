//! Data sources: CSV (RFC 4180, delimiter sniffing), XLSX (first sheet, via calamine) with column
//! type inference; and SQL DDL (`CREATE TABLE`, primary and foreign keys) for ER diagrams.

use visiocraft_doc::{ColumnKind, DataSource};

use crate::FormatError;

pub const MAX_ROWS: usize = 200_000;
pub const MAX_COLS: usize = 512;

/// Splits CSV text into records.
pub fn parse_csv(text: &str) -> Result<Vec<Vec<String>>, FormatError> {
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next().unwrap_or("");
    let delim = [',', ';', '\t', '|'].into_iter().max_by_key(|d| first.matches(*d).count()).unwrap_or(',');
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => quoted = true,
            c if c == delim => {
                row.push(std::mem::take(&mut field));
                if row.len() > MAX_COLS {
                    return Err(FormatError::TooLarge);
                }
            }
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                if !(row.len() == 1 && row[0].is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
                if rows.len() > MAX_ROWS {
                    return Err(FormatError::TooLarge);
                }
            }
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    Ok(rows)
}

fn infer(values: &[&str]) -> ColumnKind {
    let vals: Vec<&str> = values.iter().map(|v| v.trim()).filter(|v| !v.is_empty()).collect();
    if vals.is_empty() {
        return ColumnKind::Text;
    }
    if vals.iter().all(|v| v.replace(',', ".").parse::<f64>().is_ok()) {
        return ColumnKind::Number;
    }
    if vals.iter().all(|v| matches!(v.to_ascii_lowercase().as_str(), "true" | "false" | "sí" | "si" | "no" | "yes")) {
        return ColumnKind::Bool;
    }
    let date = |v: &str| {
        let p: Vec<&str> = v.split(['-', '/']).collect();
        p.len() == 3 && p.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit()))
    };
    if vals.iter().all(|v| date(v)) {
        return ColumnKind::Date;
    }
    ColumnKind::Text
}

/// A data source from records (first row = headers).
pub fn source_from_rows(name: &str, rows: Vec<Vec<String>>) -> Result<DataSource, FormatError> {
    let mut it = rows.into_iter();
    let header = it.next().ok_or_else(|| FormatError::Invalid("no header row".into()))?;
    let headers: Vec<String> =
        header.iter().enumerate().map(|(i, h)| if h.trim().is_empty() { format!("col{}", i + 1) } else { h.trim().to_string() }).collect();
    let rows: Vec<Vec<String>> = it
        .map(|mut r| {
            r.resize(headers.len(), String::new());
            r.truncate(headers.len());
            r
        })
        .collect();
    let columns = headers
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let col: Vec<&str> = rows.iter().map(|r| r.get(i).map(String::as_str).unwrap_or("")).collect();
            (h.clone(), infer(&col))
        })
        .collect();
    // The key: a column named id/key/clave/nombre, else the first.
    let key = headers.iter().position(|h| matches!(h.to_lowercase().as_str(), "id" | "key" | "clave" | "código" | "codigo")).unwrap_or(0);
    Ok(DataSource { name: name.to_string(), columns, rows, key, origin: None })
}

pub fn read_csv(name: &str, text: &str) -> Result<DataSource, FormatError> {
    source_from_rows(name, parse_csv(text)?)
}

/// The first worksheet of an XLSX workbook.
pub fn read_xlsx(name: &str, bytes: &[u8]) -> Result<DataSource, FormatError> {
    use calamine::Reader;
    let mut wb: calamine::Xlsx<_> =
        calamine::open_workbook_from_rs(std::io::Cursor::new(bytes.to_vec())).map_err(|e| FormatError::Invalid(format!("XLSX: {e}")))?;
    let sheet = wb.sheet_names().first().cloned().ok_or_else(|| FormatError::Invalid("XLSX: no sheets".into()))?;
    let range = wb.worksheet_range(&sheet).map_err(|e| FormatError::Invalid(format!("XLSX: {e}")))?;
    let rows: Vec<Vec<String>> = range.rows().take(MAX_ROWS + 1).map(|r| r.iter().take(MAX_COLS).map(|c| c.to_string()).collect()).collect();
    source_from_rows(name, rows)
}

/// A table from SQL DDL.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Table {
    pub name: String,
    /// (column, type, primary key)
    pub columns: Vec<(String, String, bool)>,
    /// (column, referenced table, referenced column)
    pub foreign: Vec<(String, String, String)>,
}

fn ident(s: &str) -> String {
    s.trim()
        .trim_matches(|c| c == '`' || c == '"' || c == '[' || c == ']')
        .rsplit('.')
        .next()
        .unwrap_or("")
        .trim_matches(|c| c == '`' || c == '"' || c == '[' || c == ']')
        .to_string()
}

/// Splits on commas outside parentheses.
fn split_top(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0;
    let mut cur = String::new();
    for c in s.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(std::mem::take(&mut cur));
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

fn refs(s: &str) -> Option<(String, String)> {
    let up = s.to_uppercase();
    let i = up.find("REFERENCES")?;
    let rest = s.get(i + 10..)?.trim();
    let (t, c) = match rest.split_once('(') {
        Some((t, c)) => (ident(t), ident(c.split(')').next().unwrap_or(""))),
        None => (ident(rest.split_whitespace().next().unwrap_or("")), "id".to_string()),
    };
    Some((t, c))
}

/// Parses `CREATE TABLE` (and `ALTER TABLE … FOREIGN KEY`) statements.
pub fn parse_sql(sql: &str) -> Result<Vec<Table>, FormatError> {
    if sql.len() > 8 * 1024 * 1024 {
        return Err(FormatError::TooLarge);
    }
    // Strip comments.
    let mut clean = String::new();
    for line in sql.lines() {
        clean.push_str(line.split("--").next().unwrap_or(""));
        clean.push('\n');
    }
    let mut tables: Vec<Table> = Vec::new();
    for stmt in clean.split(';') {
        let st = stmt.trim();
        let up = st.to_uppercase();
        if let Some(i) = up.find("CREATE TABLE") {
            let rest = st.get(i + 12..).unwrap_or("").trim();
            let rest = if rest.to_uppercase().starts_with("IF NOT EXISTS") { rest.get(13..).unwrap_or("").trim() } else { rest };
            let Some(open) = rest.find('(') else { continue };
            let name = ident(rest.get(..open).unwrap_or(""));
            let Some(close) = rest.rfind(')') else { continue };
            let body = rest.get(open + 1..close).unwrap_or("");
            let mut t = Table { name, ..Table::default() };
            let mut pks: Vec<String> = Vec::new();
            for item in split_top(body) {
                let item = item.trim();
                let iu = item.to_uppercase();
                if iu.starts_with("PRIMARY KEY") {
                    if let Some(cols) = item.split_once('(').map(|x| x.1.split(')').next().unwrap_or("")) {
                        pks.extend(cols.split(',').map(ident));
                    }
                } else if iu.starts_with("FOREIGN KEY") || iu.starts_with("CONSTRAINT") && iu.contains("FOREIGN KEY") {
                    let col = item
                        .get(iu.find("FOREIGN KEY").unwrap_or(0) + 11..)
                        .and_then(|x| x.split_once('('))
                        .map(|x| ident(x.1.split(')').next().unwrap_or("")))
                        .unwrap_or_default();
                    if let Some((rt, rc)) = refs(item) {
                        t.foreign.push((col, rt, rc));
                    }
                } else if iu.starts_with("UNIQUE")
                    || iu.starts_with("CHECK")
                    || iu.starts_with("INDEX")
                    || iu.starts_with("KEY ")
                    || iu.starts_with("CONSTRAINT")
                {
                } else {
                    let mut words = item.split_whitespace();
                    let col = ident(words.next().unwrap_or(""));
                    let ty = words.next().unwrap_or("").to_string();
                    if col.is_empty() {
                        continue;
                    }
                    let pk = iu.contains("PRIMARY KEY");
                    if let Some((rt, rc)) = refs(item) {
                        t.foreign.push((col.clone(), rt, rc));
                    }
                    t.columns.push((col, ty, pk));
                }
                if t.columns.len() > 1000 {
                    return Err(FormatError::TooLarge);
                }
            }
            for c in t.columns.iter_mut() {
                if pks.contains(&c.0) {
                    c.2 = true;
                }
            }
            tables.push(t);
        } else if up.starts_with("ALTER TABLE") && up.contains("FOREIGN KEY") {
            let name = ident(st.get(11..).unwrap_or("").split_whitespace().next().unwrap_or(""));
            let col = st
                .get(up.find("FOREIGN KEY").unwrap_or(0) + 11..)
                .and_then(|x| x.split_once('('))
                .map(|x| ident(x.1.split(')').next().unwrap_or("")))
                .unwrap_or_default();
            if let (Some((rt, rc)), Some(t)) = (refs(st), tables.iter_mut().find(|t| t.name.eq_ignore_ascii_case(&name))) {
                t.foreign.push((col, rt, rc));
            }
        }
    }
    if tables.is_empty() {
        return Err(FormatError::Invalid("no CREATE TABLE statements".into()));
    }
    Ok(tables)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_and_types() {
        let s = read_csv("x", "id;nombre;costo;activo\n1;\"Servidor; principal\";10,5;sí\n2;Router;7;no\n").unwrap();
        assert_eq!(s.columns.len(), 4);
        assert_eq!(s.columns[2].1, ColumnKind::Number);
        assert_eq!(s.columns[3].1, ColumnKind::Bool);
        assert_eq!(s.rows[0][1], "Servidor; principal");
        assert_eq!(s.row_by_key("2").map(|r| r[1].as_str()), Some("Router"));
        assert!(read_csv("x", "").is_err());
    }

    #[test]
    fn sql_ddl() {
        let t = parse_sql(
            "-- esquema\nCREATE TABLE cliente (id INT PRIMARY KEY, nombre VARCHAR(80) NOT NULL);\nCREATE TABLE IF NOT EXISTS `pedido` (\n  id INT,\n  cliente_id INT REFERENCES cliente(id),\n  total DECIMAL(10,2),\n  PRIMARY KEY (id)\n);\nCREATE TABLE linea (pedido_id INT, CONSTRAINT fk FOREIGN KEY (pedido_id) REFERENCES pedido(id));",
        )
        .unwrap();
        assert_eq!(t.len(), 3);
        assert_eq!(t[1].name, "pedido");
        assert!(t[1].columns.iter().any(|c| c.0 == "id" && c.2));
        assert_eq!(t[1].foreign, vec![("cliente_id".to_string(), "cliente".to_string(), "id".to_string())]);
        assert_eq!(t[2].foreign.len(), 1);
        assert!(parse_sql("select 1").is_err());
    }
}
