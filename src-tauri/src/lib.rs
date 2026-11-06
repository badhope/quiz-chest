mod db;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .setup(|app| {
      if cfg!(debug_assertions) {
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build(),
        )?;
      }
      let connection = db::open(app.handle())?;
      app.manage(db::Db(std::sync::Mutex::new(connection)));
      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
      db::db_load,
      db::db_path,
      db::db_save_settings,
      db::db_set_last_collection,
      db::db_set_favorite,
      db::db_clear_favorites,
      db::db_record_wrong,
      db::db_remove_wrong,
      db::db_clear_wrong_book,
      db::db_add_history,
      db::db_clear_history,
      db::db_upsert_bank,
      db::db_delete_bank,
      db::db_add_paper,
      db::db_remove_paper,
      db::db_reset_progress,
      db::db_replace_all,
    ])
    .run(tauri::generate_context!())
    .expect("error while building tauri application");
}
