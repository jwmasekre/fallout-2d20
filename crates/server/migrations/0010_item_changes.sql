-- 8.19.0: custom items the GM changed in a browser, step by step, until the
-- desktop app has them: `fallout_db::ItemChange`, each side as json.
CREATE TABLE item_changes (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  was TEXT NOT NULL,
  now TEXT NOT NULL
);
