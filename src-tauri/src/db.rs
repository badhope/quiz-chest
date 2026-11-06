use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};

pub struct Db(pub Mutex<Connection>);

const SCHEMA_VERSION: i64 = 1;

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SettingsRecord {
  pub theme: String,
  pub font_scale: String,
  pub auto_next: bool,
  pub show_sample_banks: bool,
}

impl Default for SettingsRecord {
  fn default() -> Self {
    Self {
      theme: "light".into(),
      font_scale: "normal".into(),
      auto_next: false,
      show_sample_banks: true,
    }
  }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct QuestionRecord {
  #[serde(rename = "type")]
  pub kind: String,
  pub stem: String,
  pub options: Vec<String>,
  pub answer: Vec<i64>,
  pub explanation: String,
  pub difficulty: i64,
  pub tags: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BankRecord {
  pub id: String,
  pub title: String,
  pub subtitle: String,
  pub description: String,
  pub exam: String,
  pub icon: String,
  pub accent: String,
  pub level: String,
  pub duration_min: i64,
  pub tags: Vec<String>,
  pub imported_at: i64,
  pub questions: Vec<QuestionRecord>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct WrongRecord {
  pub question_id: String,
  pub collection_id: String,
  pub wrong_count: i64,
  pub last_wrong_at: i64,
  pub last_selection: Vec<i64>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRecord {
  pub id: String,
  pub mode: String,
  pub collection_id: String,
  pub collection_title: String,
  pub domain_id: Option<String>,
  pub answered: i64,
  pub correct: i64,
  pub wrong: i64,
  pub skipped: i64,
  pub total: i64,
  pub accuracy: f64,
  pub duration_sec: i64,
  pub finished_at: i64,
  pub date_key: String,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DailyRecord {
  pub date: String,
  pub answered: i64,
  pub correct: i64,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PaperRecord {
  pub id: String,
  pub title: String,
  pub collection_ids: Vec<String>,
  pub count: i64,
  pub duration_min: i64,
  pub order: String,
  pub created_at: i64,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
  pub settings: SettingsRecord,
  pub favorites: Vec<String>,
  pub wrong_book: Vec<WrongRecord>,
  pub history: Vec<HistoryRecord>,
  pub daily: Vec<DailyRecord>,
  pub last_collection_id: Option<String>,
  pub banks: Vec<BankRecord>,
  pub papers: Vec<PaperRecord>,
}

fn json<T: Serialize>(value: &T) -> String {
  serde_json::to_string(value).unwrap_or_else(|_| "[]".into())
}

fn from_json<T: for<'de> Deserialize<'de>>(raw: String) -> T
where
  T: Default,
{
  serde_json::from_str(&raw).unwrap_or_default()
}

pub fn open(app: &AppHandle) -> Result<Connection, String> {
  let dir = app
    .path()
    .app_data_dir()
    .map_err(|error| format!("无法定位应用数据目录: {error}"))?;
  std::fs::create_dir_all(&dir).map_err(|error| format!("无法创建数据目录: {error}"))?;
  let path = dir.join("quizchest.db");
  let mut connection =
    Connection::open(&path).map_err(|error| format!("无法打开数据库 {}: {error}", path.display()))?;
  connection
    .execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;")
    .map_err(|error| format!("数据库初始化失败: {error}"))?;
  migrate(&mut connection)?;
  Ok(connection)
}

fn migrate(connection: &mut Connection) -> Result<(), String> {
  // 版本表必须先于一切存在：全新库里连 meta 都没有，直接查会报 no such table。
  connection
    .execute_batch("CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);")
    .map_err(|error| format!("创建版本表失败: {error}"))?;

  let current: i64 = connection
    .query_row("SELECT CAST(value AS INTEGER) FROM meta WHERE key = 'schema_version'", [], |row| {
      row.get(0)
    })
    .optional()
    .map_err(|error| format!("读取 schema 版本失败: {error}"))?
    .unwrap_or(0);

  if current > SCHEMA_VERSION {
    // 库是新版应用写的，当前版本不认识它的结构。宁可拒绝启动也不能用旧 SQL
    // 往里写——那会造成静默的数据损坏，而且用户无法察觉。
    return Err(format!(
      "数据库版本 {current} 高于本应用支持的 {SCHEMA_VERSION}，请升级应用后重试"
    ));
  }

  if current == SCHEMA_VERSION {
    return Ok(());
  }

  // 逐步升级：每一步只做「从 N 到 N+1」的增量，并且都在同一个事务里。
  // 这样任何一个中间步骤失败都会整体回滚，不会留下半升级的库。
  // 新增字段时追加一个 step，不要改已有 step 的内容——那会让老库的升级路径静默错位。
  let mut version = current;
  while version < SCHEMA_VERSION {
    let step = version + 1;
    let tx = connection
      .transaction()
      .map_err(|error| format!("开启迁移事务失败: {error}"))?;
    match step {
      1 => schema_v1(&tx)?,
      other => return Err(format!("缺少 schema v{other} 的迁移步骤")),
    }
    tx.execute(
      "INSERT INTO meta(key, value) VALUES('schema_version', ?1)
       ON CONFLICT(key) DO UPDATE SET value = excluded.value",
      params![step.to_string()],
    )
    .map_err(|error| format!("写入 schema 版本失败: {error}"))?;
    tx.commit().map_err(|error| format!("提交迁移失败: {error}"))?;
    version = step;
  }
  Ok(())
}

/// v1：初始表结构。只用 `IF NOT EXISTS`，因此对空库与已存在的 v1 库都安全。
fn schema_v1(tx: &Transaction) -> Result<(), String> {
  tx.execute_batch(
    r#"
      CREATE TABLE IF NOT EXISTS meta (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
      );
      CREATE TABLE IF NOT EXISTS settings (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
      );
      CREATE TABLE IF NOT EXISTS banks (
        id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        subtitle TEXT NOT NULL DEFAULT '',
        description TEXT NOT NULL DEFAULT '',
        exam TEXT NOT NULL DEFAULT '',
        icon TEXT NOT NULL DEFAULT 'book',
        accent TEXT NOT NULL DEFAULT '#315B7D',
        level TEXT NOT NULL DEFAULT '入门',
        duration_min INTEGER NOT NULL DEFAULT 20,
        tags TEXT NOT NULL DEFAULT '[]',
        imported_at INTEGER NOT NULL DEFAULT 0
      );
      CREATE TABLE IF NOT EXISTS questions (
        bank_id TEXT NOT NULL REFERENCES banks(id) ON DELETE CASCADE,
        ordinal INTEGER NOT NULL,
        type TEXT NOT NULL,
        stem TEXT NOT NULL,
        options TEXT NOT NULL DEFAULT '[]',
        answer TEXT NOT NULL DEFAULT '[]',
        explanation TEXT NOT NULL DEFAULT '',
        difficulty INTEGER NOT NULL DEFAULT 2,
        tags TEXT NOT NULL DEFAULT '[]',
        PRIMARY KEY (bank_id, ordinal)
      );
      CREATE INDEX IF NOT EXISTS idx_questions_bank ON questions(bank_id, ordinal);
      CREATE TABLE IF NOT EXISTS favorites (
        question_id TEXT PRIMARY KEY,
        created_at INTEGER NOT NULL
      );
      CREATE TABLE IF NOT EXISTS wrong_book (
        question_id TEXT PRIMARY KEY,
        collection_id TEXT NOT NULL,
        wrong_count INTEGER NOT NULL DEFAULT 0,
        last_wrong_at INTEGER NOT NULL DEFAULT 0,
        last_selection TEXT NOT NULL DEFAULT '[]'
      );
      CREATE TABLE IF NOT EXISTS history (
        id TEXT PRIMARY KEY,
        mode TEXT NOT NULL,
        collection_id TEXT NOT NULL,
        collection_title TEXT NOT NULL,
        domain_id TEXT,
        answered INTEGER NOT NULL DEFAULT 0,
        correct INTEGER NOT NULL DEFAULT 0,
        wrong INTEGER NOT NULL DEFAULT 0,
        skipped INTEGER NOT NULL DEFAULT 0,
        total INTEGER NOT NULL DEFAULT 0,
        accuracy REAL NOT NULL DEFAULT 0,
        duration_sec INTEGER NOT NULL DEFAULT 0,
        finished_at INTEGER NOT NULL,
        date_key TEXT NOT NULL
      );
      CREATE INDEX IF NOT EXISTS idx_history_finished ON history(finished_at DESC);
      CREATE TABLE IF NOT EXISTS daily (
        date TEXT PRIMARY KEY,
        answered INTEGER NOT NULL DEFAULT 0,
        correct INTEGER NOT NULL DEFAULT 0
      );
      CREATE TABLE IF NOT EXISTS papers (
        id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        collection_ids TEXT NOT NULL DEFAULT '[]',
        count INTEGER NOT NULL DEFAULT 0,
        duration_min INTEGER NOT NULL DEFAULT 0,
        "order" TEXT NOT NULL DEFAULT 'random',
        created_at INTEGER NOT NULL
      );
      "#,
  )
  .map_err(|error| format!("建表失败: {error}"))
}

fn setting(connection: &Connection, key: &str) -> Result<Option<String>, String> {
  connection
    .query_row("SELECT value FROM settings WHERE key = ?1", params![key], |row| row.get(0))
    .optional()
    .map_err(|error| format!("读取设置 {key} 失败: {error}"))
}

fn set_setting(connection: &Connection, key: &str, value: &str) -> Result<(), String> {
  connection
    .execute(
      "INSERT INTO settings(key, value) VALUES(?1, ?2)
       ON CONFLICT(key) DO UPDATE SET value = excluded.value",
      params![key, value],
    )
    .map(|_| ())
    .map_err(|error| format!("写入设置 {key} 失败: {error}"))
}

fn load_settings(connection: &Connection) -> Result<SettingsRecord, String> {
  let defaults = SettingsRecord::default();
  Ok(SettingsRecord {
    theme: setting(connection, "theme")?.unwrap_or(defaults.theme),
    font_scale: setting(connection, "fontScale")?.unwrap_or(defaults.font_scale),
    auto_next: setting(connection, "autoNext")?
      .map(|value| value == "1")
      .unwrap_or(defaults.auto_next),
    show_sample_banks: setting(connection, "showSampleBanks")?
      .map(|value| value == "1")
      .unwrap_or(defaults.show_sample_banks),
  })
}

fn load_banks(connection: &Connection) -> Result<Vec<BankRecord>, String> {
  let mut banks = Vec::new();
  {
    let mut statement = connection
      .prepare(
        "SELECT id, title, subtitle, description, exam, icon, accent, level, duration_min, tags, imported_at
         FROM banks ORDER BY imported_at DESC, rowid DESC",
      )
      .map_err(|error| format!("读取题库失败: {error}"))?;
    let rows = statement
      .query_map([], |row| {
        Ok(BankRecord {
          id: row.get(0)?,
          title: row.get(1)?,
          subtitle: row.get(2)?,
          description: row.get(3)?,
          exam: row.get(4)?,
          icon: row.get(5)?,
          accent: row.get(6)?,
          level: row.get(7)?,
          duration_min: row.get(8)?,
          tags: from_json(row.get(9)?),
          imported_at: row.get(10)?,
          questions: Vec::new(),
        })
      })
      .map_err(|error| format!("读取题库失败: {error}"))?;
    for row in rows {
      banks.push(row.map_err(|error| format!("读取题库行失败: {error}"))?);
    }
  }
  let mut statement = connection
    .prepare(
      "SELECT type, stem, options, answer, explanation, difficulty, tags
       FROM questions WHERE bank_id = ?1 ORDER BY ordinal ASC",
    )
    .map_err(|error| format!("读取题目失败: {error}"))?;
  for bank in &mut banks {
    let rows = statement
      .query_map(params![bank.id], |row| {
        Ok(QuestionRecord {
          kind: row.get(0)?,
          stem: row.get(1)?,
          options: from_json(row.get(2)?),
          answer: from_json(row.get(3)?),
          explanation: row.get(4)?,
          difficulty: row.get(5)?,
          tags: from_json(row.get(6)?),
        })
      })
      .map_err(|error| format!("读取题目失败: {error}"))?;
    for row in rows {
      bank.questions.push(row.map_err(|error| format!("读取题目行失败: {error}"))?);
    }
  }
  Ok(banks)
}

fn load_snapshot(connection: &Connection) -> Result<Snapshot, String> {
  let settings = load_settings(connection)?;
  let favorites = {
    let mut statement = connection
      .prepare("SELECT question_id FROM favorites ORDER BY created_at DESC, rowid DESC")
      .map_err(|error| format!("读取收藏失败: {error}"))?;
    let rows = statement
      .query_map([], |row| row.get::<_, String>(0))
      .map_err(|error| format!("读取收藏失败: {error}"))?;
    rows
      .collect::<Result<Vec<_>, _>>()
      .map_err(|error| format!("读取收藏行失败: {error}"))?
  };
  let wrong_book = {
    let mut statement = connection
      .prepare(
        "SELECT question_id, collection_id, wrong_count, last_wrong_at, last_selection
         FROM wrong_book ORDER BY last_wrong_at DESC",
      )
      .map_err(|error| format!("读取错题失败: {error}"))?;
    let rows = statement
      .query_map([], |row| {
        Ok(WrongRecord {
          question_id: row.get(0)?,
          collection_id: row.get(1)?,
          wrong_count: row.get(2)?,
          last_wrong_at: row.get(3)?,
          last_selection: from_json(row.get(4)?),
        })
      })
      .map_err(|error| format!("读取错题失败: {error}"))?;
    rows
      .collect::<Result<Vec<_>, _>>()
      .map_err(|error| format!("读取错题行失败: {error}"))?
  };
  let history = {
    let mut statement = connection
      .prepare(
        "SELECT id, mode, collection_id, collection_title, domain_id, answered, correct, wrong,
                skipped, total, accuracy, duration_sec, finished_at, date_key
         FROM history ORDER BY finished_at DESC LIMIT 100",
      )
      .map_err(|error| format!("读取练习记录失败: {error}"))?;
    let rows = statement
      .query_map([], |row| {
        Ok(HistoryRecord {
          id: row.get(0)?,
          mode: row.get(1)?,
          collection_id: row.get(2)?,
          collection_title: row.get(3)?,
          domain_id: row.get(4)?,
          answered: row.get(5)?,
          correct: row.get(6)?,
          wrong: row.get(7)?,
          skipped: row.get(8)?,
          total: row.get(9)?,
          accuracy: row.get(10)?,
          duration_sec: row.get(11)?,
          finished_at: row.get(12)?,
          date_key: row.get(13)?,
        })
      })
      .map_err(|error| format!("读取练习记录失败: {error}"))?;
    rows
      .collect::<Result<Vec<_>, _>>()
      .map_err(|error| format!("读取记录行失败: {error}"))?
  };
  let daily = {
    let mut statement = connection
      .prepare("SELECT date, answered, correct FROM daily ORDER BY date ASC")
      .map_err(|error| format!("读取每日统计失败: {error}"))?;
    let rows = statement
      .query_map([], |row| {
        Ok(DailyRecord {
          date: row.get(0)?,
          answered: row.get(1)?,
          correct: row.get(2)?,
        })
      })
      .map_err(|error| format!("读取每日统计失败: {error}"))?;
    rows
      .collect::<Result<Vec<_>, _>>()
      .map_err(|error| format!("读取每日统计行失败: {error}"))?
  };
  let papers = {
    let mut statement = connection
      .prepare(
        "SELECT id, title, collection_ids, count, duration_min, \"order\", created_at
         FROM papers ORDER BY created_at DESC LIMIT 20",
      )
      .map_err(|error| format!("读取组卷失败: {error}"))?;
    let rows = statement
      .query_map([], |row| {
        Ok(PaperRecord {
          id: row.get(0)?,
          title: row.get(1)?,
          collection_ids: from_json(row.get(2)?),
          count: row.get(3)?,
          duration_min: row.get(4)?,
          order: row.get(5)?,
          created_at: row.get(6)?,
        })
      })
      .map_err(|error| format!("读取组卷失败: {error}"))?;
    rows
      .collect::<Result<Vec<_>, _>>()
      .map_err(|error| format!("读取组卷行失败: {error}"))?
  };
  Ok(Snapshot {
    settings,
    favorites,
    wrong_book,
    history,
    daily,
    last_collection_id: setting(connection, "lastCollectionId")?,
    banks: load_banks(connection)?,
    papers,
  })
}

fn lock<'a>(db: &'a State<Db>) -> Result<std::sync::MutexGuard<'a, Connection>, String> {
  db.0.lock().map_err(|_| "数据库连接已被占用".to_string())
}

fn upsert_bank(tx: &Transaction, bank: &BankRecord) -> Result<(), String> {
  tx.execute(
    "INSERT INTO banks(id, title, subtitle, description, exam, icon, accent, level, duration_min, tags, imported_at)
     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
     ON CONFLICT(id) DO UPDATE SET
       title = excluded.title, subtitle = excluded.subtitle, description = excluded.description,
       exam = excluded.exam, icon = excluded.icon, accent = excluded.accent, level = excluded.level,
       duration_min = excluded.duration_min, tags = excluded.tags, imported_at = excluded.imported_at",
    params![
      bank.id,
      bank.title,
      bank.subtitle,
      bank.description,
      bank.exam,
      bank.icon,
      bank.accent,
      bank.level,
      bank.duration_min,
      json(&bank.tags),
      bank.imported_at
    ],
  )
  .map_err(|error| format!("写入题库失败: {error}"))?;
  tx.execute("DELETE FROM questions WHERE bank_id = ?1", params![bank.id])
    .map_err(|error| format!("清理旧题目失败: {error}"))?;
  for (index, question) in bank.questions.iter().enumerate() {
    tx.execute(
      "INSERT INTO questions(bank_id, ordinal, type, stem, options, answer, explanation, difficulty, tags)
       VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
      params![
        bank.id,
        index as i64 + 1,
        question.kind,
        question.stem,
        json(&question.options),
        json(&question.answer),
        question.explanation,
        question.difficulty,
        json(&question.tags)
      ],
    )
    .map_err(|error| format!("写入题目失败: {error}"))?;
  }
  Ok(())
}

fn replace_all(connection: &mut Connection, snapshot: &Snapshot) -> Result<(), String> {
  let tx = connection.transaction().map_err(|error| format!("开启事务失败: {error}"))?;
  tx.execute_batch(
    "DELETE FROM questions; DELETE FROM banks; DELETE FROM favorites; DELETE FROM wrong_book;
     DELETE FROM history; DELETE FROM daily; DELETE FROM papers; DELETE FROM settings;",
  )
  .map_err(|error| format!("清空旧数据失败: {error}"))?;
  save_settings_tx(&tx, &snapshot.settings)?;
  set_setting_tx(&tx, "lastCollectionId", snapshot.last_collection_id.as_deref().unwrap_or(""))?;
  for (index, favorite) in snapshot.favorites.iter().enumerate() {
    tx.execute(
      "INSERT INTO favorites(question_id, created_at) VALUES(?1, ?2)",
      params![favorite, snapshot.favorites.len() as i64 - index as i64],
    )
    .map_err(|error| format!("写入收藏失败: {error}"))?;
  }
  for bank in &snapshot.banks {
    upsert_bank(&tx, bank)?;
  }
  for wrong in &snapshot.wrong_book {
    tx.execute(
      "INSERT INTO wrong_book(question_id, collection_id, wrong_count, last_wrong_at, last_selection)
       VALUES(?1, ?2, ?3, ?4, ?5)",
      params![
        wrong.question_id,
        wrong.collection_id,
        wrong.wrong_count,
        wrong.last_wrong_at,
        json(&wrong.last_selection)
      ],
    )
    .map_err(|error| format!("写入错题失败: {error}"))?;
  }
  for entry in &snapshot.history {
    insert_history_tx(&tx, entry)?;
  }
  for day in &snapshot.daily {
    tx.execute(
      "INSERT INTO daily(date, answered, correct) VALUES(?1, ?2, ?3)
       ON CONFLICT(date) DO UPDATE SET answered = excluded.answered, correct = excluded.correct",
      params![day.date, day.answered, day.correct],
    )
    .map_err(|error| format!("写入每日统计失败: {error}"))?;
  }
  for paper in &snapshot.papers {
    tx.execute(
      "INSERT INTO papers(id, title, collection_ids, count, duration_min, \"order\", created_at)
       VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
      params![
        paper.id,
        paper.title,
        json(&paper.collection_ids),
        paper.count,
        paper.duration_min,
        paper.order,
        paper.created_at
      ],
    )
    .map_err(|error| format!("写入组卷失败: {error}"))?;
  }
  tx.commit().map_err(|error| format!("提交事务失败: {error}"))
}

fn set_setting_tx(tx: &Transaction, key: &str, value: &str) -> Result<(), String> {
  tx.execute(
    "INSERT INTO settings(key, value) VALUES(?1, ?2)
     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    params![key, value],
  )
  .map(|_| ())
  .map_err(|error| format!("写入设置 {key} 失败: {error}"))
}

fn save_settings_tx(tx: &Transaction, settings: &SettingsRecord) -> Result<(), String> {
  set_setting_tx(tx, "theme", &settings.theme)?;
  set_setting_tx(tx, "fontScale", &settings.font_scale)?;
  set_setting_tx(tx, "autoNext", if settings.auto_next { "1" } else { "0" })?;
  set_setting_tx(
    tx,
    "showSampleBanks",
    if settings.show_sample_banks { "1" } else { "0" },
  )
}

fn insert_history_tx(tx: &Transaction, entry: &HistoryRecord) -> Result<(), String> {
  tx.execute(
    "INSERT INTO history(id, mode, collection_id, collection_title, domain_id, answered, correct,
                         wrong, skipped, total, accuracy, duration_sec, finished_at, date_key)
     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
     ON CONFLICT(id) DO UPDATE SET
       answered = excluded.answered, correct = excluded.correct, wrong = excluded.wrong,
       skipped = excluded.skipped, accuracy = excluded.accuracy, duration_sec = excluded.duration_sec",
    params![
      entry.id,
      entry.mode,
      entry.collection_id,
      entry.collection_title,
      entry.domain_id,
      entry.answered,
      entry.correct,
      entry.wrong,
      entry.skipped,
      entry.total,
      entry.accuracy,
      entry.duration_sec,
      entry.finished_at,
      entry.date_key
    ],
  )
  .map(|_| ())
  .map_err(|error| format!("写入练习记录失败: {error}"))
}

#[tauri::command]
pub fn db_load(db: State<Db>) -> Result<Snapshot, String> {
  let connection = lock(&db)?;
  load_snapshot(&connection)
}

#[tauri::command]
pub fn db_path(app: AppHandle) -> Result<String, String> {
  let dir = app
    .path()
    .app_data_dir()
    .map_err(|error| format!("无法定位应用数据目录: {error}"))?;
  Ok(Path::new(&dir).join("quizchest.db").display().to_string())
}

#[tauri::command]
pub fn db_save_settings(db: State<Db>, settings: SettingsRecord) -> Result<(), String> {
  let mut connection = lock(&db)?;
  let tx = connection.transaction().map_err(|error| format!("开启事务失败: {error}"))?;
  save_settings_tx(&tx, &settings)?;
  tx.commit().map_err(|error| format!("提交失败: {error}"))
}

#[tauri::command]
pub fn db_set_last_collection(db: State<Db>, collection_id: Option<String>) -> Result<(), String> {
  let connection = lock(&db)?;
  set_setting(&connection, "lastCollectionId", collection_id.as_deref().unwrap_or(""))
}

#[tauri::command]
pub fn db_set_favorite(db: State<Db>, question_id: String, favorite: bool) -> Result<(), String> {
  let connection = lock(&db)?;
  if favorite {
    connection
      .execute(
        "INSERT INTO favorites(question_id, created_at) VALUES(?1, ?2)
         ON CONFLICT(question_id) DO NOTHING",
        params![question_id, chrono_millis()],
      )
      .map(|_| ())
  } else {
    connection
      .execute("DELETE FROM favorites WHERE question_id = ?1", params![question_id])
      .map(|_| ())
  }
  .map_err(|error| format!("更新收藏失败: {error}"))
}

#[tauri::command]
pub fn db_clear_favorites(db: State<Db>) -> Result<(), String> {
  let connection = lock(&db)?;
  connection
    .execute("DELETE FROM favorites", [])
    .map(|_| ())
    .map_err(|error| format!("清空收藏失败: {error}"))
}

#[tauri::command]
pub fn db_record_wrong(
  db: State<Db>,
  entry: WrongRecord,
  replace: bool,
) -> Result<(), String> {
  let connection = lock(&db)?;
  if replace {
    connection
      .execute(
        "INSERT INTO wrong_book(question_id, collection_id, wrong_count, last_wrong_at, last_selection)
         VALUES(?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(question_id) DO UPDATE SET
           collection_id = excluded.collection_id, wrong_count = excluded.wrong_count,
           last_wrong_at = excluded.last_wrong_at, last_selection = excluded.last_selection",
        params![
          entry.question_id,
          entry.collection_id,
          entry.wrong_count,
          entry.last_wrong_at,
          json(&entry.last_selection)
        ],
      )
      .map(|_| ())
  } else {
    connection
      .execute(
        "INSERT INTO wrong_book(question_id, collection_id, wrong_count, last_wrong_at, last_selection)
         VALUES(?1, ?2, 1, ?3, ?4)
         ON CONFLICT(question_id) DO UPDATE SET
           wrong_count = wrong_book.wrong_count + 1,
           last_wrong_at = excluded.last_wrong_at,
           last_selection = excluded.last_selection",
        params![
          entry.question_id,
          entry.collection_id,
          entry.last_wrong_at,
          json(&entry.last_selection)
        ],
      )
      .map(|_| ())
  }
  .map_err(|error| format!("写入错题失败: {error}"))
}

#[tauri::command]
pub fn db_remove_wrong(db: State<Db>, question_id: String) -> Result<(), String> {
  let connection = lock(&db)?;
  connection
    .execute("DELETE FROM wrong_book WHERE question_id = ?1", params![question_id])
    .map(|_| ())
    .map_err(|error| format!("删除错题失败: {error}"))
}

#[tauri::command]
pub fn db_clear_wrong_book(db: State<Db>) -> Result<(), String> {
  let connection = lock(&db)?;
  connection
    .execute("DELETE FROM wrong_book", [])
    .map(|_| ())
    .map_err(|error| format!("清空错题失败: {error}"))
}

#[tauri::command]
pub fn db_add_history(db: State<Db>, entry: HistoryRecord) -> Result<(), String> {
  let mut connection = lock(&db)?;
  let tx = connection.transaction().map_err(|error| format!("开启事务失败: {error}"))?;
  insert_history_tx(&tx, &entry)?;
  tx.execute(
    "INSERT INTO daily(date, answered, correct) VALUES(?1, ?2, ?3)
     ON CONFLICT(date) DO UPDATE SET
       answered = daily.answered + excluded.answered,
       correct = daily.correct + excluded.correct",
    params![entry.date_key, entry.answered, entry.correct],
  )
  .map_err(|error| format!("更新每日统计失败: {error}"))?;
  tx.execute(
    "DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY finished_at DESC LIMIT 100)",
    [],
  )
  .map_err(|error| format!("裁剪历史记录失败: {error}"))?;
  tx.commit().map_err(|error| format!("提交失败: {error}"))
}

#[tauri::command]
pub fn db_clear_history(db: State<Db>) -> Result<(), String> {
  let mut connection = lock(&db)?;
  let tx = connection.transaction().map_err(|error| format!("开启事务失败: {error}"))?;
  tx.execute("DELETE FROM history", [])
    .map_err(|error| format!("清空记录失败: {error}"))?;
  tx.execute("DELETE FROM daily", [])
    .map_err(|error| format!("清空每日统计失败: {error}"))?;
  tx.commit().map_err(|error| format!("提交失败: {error}"))
}

#[tauri::command]
pub fn db_upsert_bank(db: State<Db>, bank: BankRecord) -> Result<(), String> {
  let mut connection = lock(&db)?;
  let tx = connection.transaction().map_err(|error| format!("开启事务失败: {error}"))?;
  upsert_bank(&tx, &bank)?;
  tx.commit().map_err(|error| format!("提交失败: {error}"))
}

#[tauri::command]
pub fn db_delete_bank(db: State<Db>, bank_id: String) -> Result<(), String> {
  let connection = lock(&db)?;
  connection
    .execute("DELETE FROM banks WHERE id = ?1", params![bank_id])
    .map(|_| ())
    .map_err(|error| format!("删除题库失败: {error}"))
}

#[tauri::command]
pub fn db_add_paper(db: State<Db>, paper: PaperRecord) -> Result<(), String> {
  let mut connection = lock(&db)?;
  let tx = connection.transaction().map_err(|error| format!("开启事务失败: {error}"))?;
  tx.execute(
    "INSERT INTO papers(id, title, collection_ids, count, duration_min, \"order\", created_at)
     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)
     ON CONFLICT(id) DO UPDATE SET title = excluded.title, collection_ids = excluded.collection_ids,
       count = excluded.count, duration_min = excluded.duration_min, \"order\" = excluded.\"order\"",
    params![
      paper.id,
      paper.title,
      json(&paper.collection_ids),
      paper.count,
      paper.duration_min,
      paper.order,
      paper.created_at
    ],
  )
  .map_err(|error| format!("写入组卷失败: {error}"))?;
  tx.execute(
    "DELETE FROM papers WHERE id NOT IN (SELECT id FROM papers ORDER BY created_at DESC LIMIT 20)",
    [],
  )
  .map_err(|error| format!("裁剪组卷历史失败: {error}"))?;
  tx.commit().map_err(|error| format!("提交失败: {error}"))
}

#[tauri::command]
pub fn db_remove_paper(db: State<Db>, paper_id: String) -> Result<(), String> {
  let connection = lock(&db)?;
  connection
    .execute("DELETE FROM papers WHERE id = ?1", params![paper_id])
    .map(|_| ())
    .map_err(|error| format!("删除组卷失败: {error}"))
}

#[tauri::command]
pub fn db_reset_progress(db: State<Db>) -> Result<(), String> {
  let mut connection = lock(&db)?;
  let tx = connection.transaction().map_err(|error| format!("开启事务失败: {error}"))?;
  tx.execute_batch(
    "DELETE FROM favorites; DELETE FROM wrong_book; DELETE FROM history; DELETE FROM daily;",
  )
  .map_err(|error| format!("重置失败: {error}"))?;
  set_setting_tx(&tx, "lastCollectionId", "")?;
  tx.commit().map_err(|error| format!("提交失败: {error}"))
}

#[tauri::command]
pub fn db_replace_all(db: State<Db>, snapshot: Snapshot) -> Result<(), String> {
  let mut connection = lock(&db)?;
  replace_all(&mut connection, &snapshot)
}

fn chrono_millis() -> i64 {
  std::time::SystemTime::now()
    .duration_since(std::time::UNIX_EPOCH)
    .map(|duration| duration.as_millis() as i64)
    .unwrap_or(0)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn memory() -> Connection {
    let mut connection = Connection::open_in_memory().unwrap();
    migrate(&mut connection).unwrap();
    connection
  }

  #[test]
  fn round_trips_snapshot() {
    let mut connection = memory();
    let snapshot = Snapshot {
      settings: SettingsRecord {
        theme: "dark".into(),
        font_scale: "large".into(),
        auto_next: true,
        show_sample_banks: false,
      },
      favorites: vec!["bank-1-1".into()],
      wrong_book: vec![WrongRecord {
        question_id: "bank-1-2".into(),
        collection_id: "bank".into(),
        wrong_count: 3,
        last_wrong_at: 42,
        last_selection: vec![1, 2],
      }],
      history: vec![HistoryRecord {
        id: "h1".into(),
        mode: "exam".into(),
        collection_id: "bank".into(),
        collection_title: "题库".into(),
        domain_id: Some("imported".into()),
        answered: 2,
        correct: 1,
        wrong: 1,
        skipped: 0,
        total: 2,
        accuracy: 50.0,
        duration_sec: 61,
        finished_at: 1000,
        date_key: "2026-11-06".into(),
      }],
      daily: vec![DailyRecord { date: "2026-11-06".into(), answered: 2, correct: 1 }],
      last_collection_id: Some("bank".into()),
      banks: vec![BankRecord {
        id: "bank".into(),
        title: "示例".into(),
        subtitle: "副标题".into(),
        description: "描述".into(),
        exam: "考试".into(),
        icon: "book".into(),
        accent: "#000000".into(),
        level: "进阶".into(),
        duration_min: 30,
        tags: vec!["a".into()],
        imported_at: 7,
        questions: vec![
          QuestionRecord {
            kind: "single".into(),
            stem: "题干".into(),
            options: vec!["A".into(), "B".into()],
            answer: vec![0],
            explanation: "解析".into(),
            difficulty: 2,
            tags: vec![],
          },
          QuestionRecord {
            kind: "judge".into(),
            stem: "判断题".into(),
            options: vec!["对".into(), "错".into()],
            answer: vec![1],
            explanation: "".into(),
            difficulty: 1,
            tags: vec![],
          },
        ],
      }],
      papers: vec![PaperRecord {
        id: "p1".into(),
        title: "卷".into(),
        collection_ids: vec!["bank".into()],
        count: 2,
        duration_min: 20,
        order: "random".into(),
        created_at: 11,
      }],
    };
    replace_all(&mut connection, &snapshot).unwrap();
    let loaded = load_snapshot(&connection).unwrap();
    assert_eq!(loaded.banks.len(), 1);
    assert_eq!(loaded.banks[0].questions.len(), 2);
    assert_eq!(loaded.banks[0].questions[1].kind, "judge");
    assert_eq!(loaded.favorites, vec!["bank-1-1".to_string()]);
    assert_eq!(loaded.wrong_book[0].wrong_count, 3);
    assert_eq!(loaded.history[0].accuracy, 50.0);
    assert_eq!(loaded.daily[0].answered, 2);
    assert!(!loaded.settings.show_sample_banks);
    assert_eq!(loaded.papers[0].collection_ids, vec!["bank".to_string()]);
  }

  #[test]
  fn deleting_bank_cascades_questions() {
    let mut connection = memory();
    let tx = connection.transaction().unwrap();
    upsert_bank(
      &tx,
      &BankRecord {
        id: "b".into(),
        title: "t".into(),
        subtitle: String::new(),
        description: String::new(),
        exam: String::new(),
        icon: "book".into(),
        accent: "#000".into(),
        level: "入门".into(),
        duration_min: 10,
        tags: vec![],
        imported_at: 1,
        questions: vec![QuestionRecord {
          kind: "single".into(),
          stem: "s".into(),
          options: vec![],
          answer: vec![0],
          explanation: String::new(),
          difficulty: 1,
          tags: vec![],
        }],
      },
    )
    .unwrap();
    tx.commit().unwrap();
    connection.execute("DELETE FROM banks WHERE id = 'b'", []).unwrap();
    let remaining: i64 = connection
      .query_row("SELECT COUNT(*) FROM questions", [], |row| row.get(0))
      .unwrap();
    assert_eq!(remaining, 0);
  }

  fn version_of(connection: &Connection) -> i64 {
    connection
      .query_row("SELECT CAST(value AS INTEGER) FROM meta WHERE key = 'schema_version'", [], |row| {
        row.get(0)
      })
      .optional()
      .unwrap()
      .unwrap_or(0)
  }

  #[test]
  fn fresh_database_reaches_current_schema_version() {
    let connection = memory();
    assert_eq!(version_of(&connection), SCHEMA_VERSION);
  }

  #[test]
  fn migrating_an_existing_v1_database_is_idempotent_and_keeps_data() {
    // 模拟「用户已经在用 v1」：手工建出 v1 结构并写入数据，再跑一次 migrate。
    // 这是升级路径的真正风险点——重复执行不能清空或重建用户数据。
    let mut connection = Connection::open_in_memory().unwrap();
    connection
      .execute_batch("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);")
      .unwrap();
    let tx = connection.transaction().unwrap();
    schema_v1(&tx).unwrap();
    tx.commit().unwrap();
    connection
      .execute("INSERT INTO meta(key, value) VALUES('schema_version', '1')", [])
      .unwrap();

    let tx = connection.transaction().unwrap();
    upsert_bank(
      &tx,
      &BankRecord {
        id: "kept".into(),
        title: "已有题库".into(),
        subtitle: String::new(),
        description: String::new(),
        exam: String::new(),
        icon: "book".into(),
        accent: "#000".into(),
        level: "入门".into(),
        duration_min: 10,
        tags: vec![],
        imported_at: 1,
        questions: vec![QuestionRecord {
          kind: "single".into(),
          stem: "题干".into(),
          options: vec!["A".into()],
          answer: vec![0],
          explanation: String::new(),
          difficulty: 1,
          tags: vec![],
        }],
      },
    )
    .unwrap();
    tx.commit().unwrap();

    migrate(&mut connection).unwrap();
    migrate(&mut connection).unwrap();

    assert_eq!(version_of(&connection), SCHEMA_VERSION);
    let banks = load_banks(&connection).unwrap();
    assert_eq!(banks.len(), 1, "迁移不应清空已有题库");
    assert_eq!(banks[0].id, "kept");
    assert_eq!(banks[0].questions.len(), 1);
  }

  #[test]
  fn unknown_future_version_is_rejected_instead_of_downgraded() {
    // 用新版应用写过的库在老版本里打开：必须报错，不能把 schema_version 降回去，
    // 也不能继续用旧 SQL 往里写。
    let mut connection = Connection::open_in_memory().unwrap();
    connection
      .execute_batch("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);")
      .unwrap();
    connection
      .execute(
        "INSERT INTO meta(key, value) VALUES('schema_version', ?1)",
        params![(SCHEMA_VERSION + 1).to_string()],
      )
      .unwrap();

    let error = migrate(&mut connection).unwrap_err();
    assert!(error.contains("高于本应用支持"), "错误信息应说明版本过高: {error}");
    assert_eq!(version_of(&connection), SCHEMA_VERSION + 1);
  }
}
