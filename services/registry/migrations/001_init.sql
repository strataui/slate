-- Slate Extension Registry & Marketplace Schema (PostgreSQL / SQLite)

CREATE TABLE IF NOT EXISTS publishers (
    id            TEXT PRIMARY KEY,
    handle        TEXT NOT NULL UNIQUE,
    display_name  TEXT NOT NULL,
    email         TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    verified      BOOLEAN NOT NULL DEFAULT FALSE,
    created_at    TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS api_tokens (
    id            TEXT PRIMARY KEY,
    publisher_id  TEXT NOT NULL REFERENCES publishers(id) ON DELETE CASCADE,
    name          TEXT NOT NULL,
    token_hash    TEXT NOT NULL UNIQUE,
    scopes        TEXT NOT NULL,
    created_at    TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    expires_at    TIMESTAMP
);

CREATE TABLE IF NOT EXISTS extensions (
    id              TEXT PRIMARY KEY,
    publisher_id    TEXT NOT NULL REFERENCES publishers(id) ON DELETE CASCADE,
    publisher_name  TEXT NOT NULL,
    name            TEXT NOT NULL,
    display_name    TEXT NOT NULL,
    description     TEXT NOT NULL,
    runtime         TEXT NOT NULL,
    categories      TEXT NOT NULL,
    tags            TEXT NOT NULL,
    capabilities    TEXT NOT NULL,
    downloads       BIGINT NOT NULL DEFAULT 0,
    latest_version  TEXT NOT NULL,
    created_at      TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at      TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS extension_versions (
    extension_id  TEXT NOT NULL REFERENCES extensions(id) ON DELETE CASCADE,
    version       TEXT NOT NULL,
    sha256        TEXT NOT NULL,
    signature_b64 TEXT NOT NULL,
    size_bytes    BIGINT NOT NULL,
    readme        TEXT NOT NULL,
    manifest_json TEXT NOT NULL,
    yanked        BOOLEAN NOT NULL DEFAULT FALSE,
    published_at  TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (extension_id, version)
);

CREATE INDEX IF NOT EXISTS idx_extensions_downloads ON extensions (downloads DESC);
CREATE INDEX IF NOT EXISTS idx_extensions_updated ON extensions (updated_at DESC);
