PRAGMA journal_mode=WAL;
CREATE TABLE IF NOT EXISTS users(email TEXT PRIMARY KEY, hash TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS sessions(token TEXT PRIMARY KEY,owner TEXT REFERENCES users(email),expires INTEGER);
CREATE TABLE IF NOT EXISTS bots(
 id TEXT PRIMARY KEY, owner TEXT REFERENCES users(email), name TEXT,
 welcome TEXT DEFAULT 'Hi! What can I help you with today?',
 color TEXT DEFAULT '#5452d6',persona TEXT DEFAULT 'Be concise and helpful. Reply in the customer’s language.',
 prompts TEXT DEFAULT 'What are your hours?|How can I book?'
);
CREATE TABLE IF NOT EXISTS docs(id TEXT PRIMARY KEY,bot TEXT REFERENCES bots(id) ON DELETE CASCADE,title TEXT,body TEXT);
CREATE TABLE IF NOT EXISTS events(id TEXT PRIMARY KEY,bot TEXT REFERENCES bots(id) ON DELETE CASCADE,kind TEXT,info TEXT,created INTEGER DEFAULT(unixepoch()));
CREATE INDEX IF NOT EXISTS by_bot ON events(bot,created);
CREATE INDEX IF NOT EXISTS by_source ON docs(bot);
CREATE TABLE IF NOT EXISTS usage_window(
 bot TEXT PRIMARY KEY REFERENCES bots(id) ON DELETE CASCADE,
 minute INTEGER NOT NULL,requests INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS purchases(
 ref TEXT PRIMARY KEY,owner TEXT REFERENCES users(email),provider TEXT,remote TEXT,plan TEXT,paid INTEGER DEFAULT 0,
 UNIQUE(provider,remote));
CREATE TABLE IF NOT EXISTS plans(owner TEXT PRIMARY KEY REFERENCES users(email),tier TEXT,expires INTEGER);
CREATE TABLE IF NOT EXISTS deliveries(id TEXT PRIMARY KEY,created INTEGER DEFAULT(unixepoch()));
CREATE TABLE IF NOT EXISTS monthly(bot TEXT PRIMARY KEY REFERENCES bots(id) ON DELETE CASCADE,period TEXT,used INTEGER);
