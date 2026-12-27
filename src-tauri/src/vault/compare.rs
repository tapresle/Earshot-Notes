use rusqlite::{Connection, Rows, Statement};

const SCHEMA: &str = "SELECT type, name, tbl_name, sql FROM sqlite_master ORDER BY type, name";

#[derive(Debug, thiserror::Error)]
pub enum CompareError {
    #[error("the copy differs from the original in {0}")]
    Different(String),
    #[error("the databases couldn't be compared: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

pub fn require_same(original: &Connection, copy: &Connection) -> Result<(), CompareError> {
    require_same_rows("user_version", "PRAGMA user_version", original, copy)?;
    require_same_rows("the schema", SCHEMA, original, copy)?;
    for table in stored_tables(original)? {
        require_same_rows(&table.name, &table.all_rows(), original, copy)?;
    }
    if is_intact(original)? && !is_intact(copy)? {
        return Err(CompareError::Different("its structure".into()));
    }
    Ok(())
}

struct Table {
    name: String,
    has_row_ids: bool,
}

impl Table {
    fn all_rows(&self) -> String {
        let name = self.name.replace('"', "\"\"");
        if self.has_row_ids {
            format!("SELECT rowid, * FROM \"{name}\" ORDER BY rowid")
        } else {
            format!("SELECT * FROM \"{name}\" ORDER BY 1, 2")
        }
    }
}

fn stored_tables(conn: &Connection) -> rusqlite::Result<Vec<Table>> {
    conn.prepare(
        "SELECT name, wr FROM pragma_table_list
         WHERE schema = 'main' AND type IN ('table', 'shadow') AND name <> 'sqlite_schema'
         ORDER BY name",
    )?
    .query_map([], |row| {
        Ok(Table {
            name: row.get(0)?,
            has_row_ids: !row.get::<_, bool>(1)?,
        })
    })?
    .collect()
}

fn require_same_rows(
    what: &str,
    sql: &str,
    original: &Connection,
    copy: &Connection,
) -> Result<(), CompareError> {
    let (mut original, mut copy) = (original.prepare(sql)?, copy.prepare(sql)?);
    if same_rows(&mut original, &mut copy)? {
        Ok(())
    } else {
        Err(CompareError::Different(what.to_owned()))
    }
}

fn same_rows(original: &mut Statement, copy: &mut Statement) -> rusqlite::Result<bool> {
    let columns = original.column_count();
    if columns != copy.column_count() {
        return Ok(false);
    }
    let (mut original, mut copy) = (original.query([])?, copy.query([])?);
    loop {
        match next_row_is_same(&mut original, &mut copy, columns)? {
            Some(true) => {}
            Some(false) => return Ok(false),
            None => return Ok(true),
        }
    }
}

fn next_row_is_same(
    original: &mut Rows,
    copy: &mut Rows,
    columns: usize,
) -> rusqlite::Result<Option<bool>> {
    let (original, copy) = match (original.next()?, copy.next()?) {
        (None, None) => return Ok(None),
        (Some(original), Some(copy)) => (original, copy),
        _ => return Ok(Some(false)),
    };
    for column in 0..columns {
        if original.get_ref(column)? != copy.get_ref(column)? {
            return Ok(Some(false));
        }
    }
    Ok(Some(true))
}

fn is_intact(conn: &Connection) -> rusqlite::Result<bool> {
    let first: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    Ok(first == "ok")
}

#[cfg(test)]
mod tests;
