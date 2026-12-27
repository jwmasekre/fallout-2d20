-- What the GM shows a party and only the GM changes (8.8.0): its vehicles.
-- `fallout_net::web::PartyPage` as JSON, from the desktop app.
CREATE TABLE party_pages (
  party_id TEXT PRIMARY KEY,
  page TEXT NOT NULL
);
