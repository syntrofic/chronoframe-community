CREATE TABLE IF NOT EXISTS accounts (
    id TEXT PRIMARY KEY,
    issuer TEXT NOT NULL,
    subject TEXT NOT NULL,
    UNIQUE (issuer, subject)
);

CREATE TABLE IF NOT EXISTS account_names (
    owner TEXT PRIMARY KEY REFERENCES accounts(id),
    username TEXT NOT NULL UNIQUE COLLATE NOCASE
);

CREATE TABLE IF NOT EXISTS sessions (
    digest TEXT PRIMARY KEY,
    owner TEXT NOT NULL REFERENCES accounts(id),
    expires_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS account_profiles (
    owner TEXT PRIMARY KEY REFERENCES accounts(id),
    initialized_at INTEGER
);

CREATE TABLE IF NOT EXISTS profile_avatars (
    owner TEXT PRIMARY KEY REFERENCES accounts(id),
    object_id TEXT NOT NULL UNIQUE,
    bytes INTEGER NOT NULL CHECK(bytes > 0),
    width INTEGER NOT NULL CHECK(width > 0),
    height INTEGER NOT NULL CHECK(height > 0),
    updated_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE TABLE IF NOT EXISTS profile_revisions (
    seq INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    owner TEXT NOT NULL REFERENCES accounts(id),
    body TEXT NOT NULL CHECK(json_valid(body)),
    state TEXT NOT NULL CHECK(state IN ('pending','approved','rejected','superseded')),
    review_lease TEXT,
    review_until INTEGER,
    reason TEXT,
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE INDEX IF NOT EXISTS profile_revisions_owner ON profile_revisions(owner,seq DESC);
CREATE UNIQUE INDEX IF NOT EXISTS profile_revisions_pending ON profile_revisions(owner) WHERE state='pending';
CREATE INDEX IF NOT EXISTS profile_revisions_claim ON profile_revisions(seq) WHERE state='pending';

CREATE TABLE IF NOT EXISTS schema_migrations (
    name TEXT PRIMARY KEY,
    applied_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE TABLE IF NOT EXISTS uploads (
    id TEXT PRIMARY KEY,
    owner TEXT NOT NULL REFERENCES accounts(id),
    request_key TEXT NOT NULL,
    name TEXT NOT NULL,
    checksum TEXT NOT NULL,
    source BLOB,
    state TEXT NOT NULL CHECK (state IN (
        'queued', 'converting', 'pending_review', 'approved', 'rejected', 'failed',
        'deleting', 'deleted', 'submission_unknown'
    )),
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    next_at INTEGER NOT NULL DEFAULT (unixepoch()),
    job_id TEXT,
    object_id TEXT UNIQUE,
    bytes INTEGER,
    width INTEGER,
    height INTEGER,
    failure TEXT,
    review_lease TEXT,
    review_until INTEGER,
    review_reason TEXT,
    UNIQUE (owner, request_key)
);

CREATE INDEX IF NOT EXISTS uploads_owner ON uploads(owner, state);
CREATE INDEX IF NOT EXISTS uploads_work ON uploads(next_at)
    WHERE state IN ('queued', 'converting', 'deleting');
CREATE INDEX IF NOT EXISTS uploads_review ON uploads(review_until, created_at)
    WHERE state='pending_review';

CREATE TABLE IF NOT EXISTS auth_flows (
    digest TEXT PRIMARY KEY,
    browser TEXT NOT NULL,
    nonce TEXT NOT NULL,
    verifier TEXT NOT NULL,
    expires_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS source_facts (
    photo_id TEXT PRIMARY KEY REFERENCES uploads(id),
    body TEXT NOT NULL CHECK(json_valid(body))
);

CREATE TABLE IF NOT EXISTS albums (
    id TEXT PRIMARY KEY,
    owner TEXT NOT NULL REFERENCES accounts(id),
    withdrawal INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE INDEX IF NOT EXISTS albums_owner ON albums(owner, created_at, id);

CREATE TABLE IF NOT EXISTS edits (
    seq INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    target_type TEXT NOT NULL CHECK(target_type IN ('photo','album')),
    target_id TEXT NOT NULL,
    body TEXT NOT NULL CHECK(json_valid(body)),
    state TEXT NOT NULL CHECK(state IN ('pending','approved','rejected','superseded')),
    review_lease TEXT,
    review_until INTEGER,
    reason TEXT
);

CREATE INDEX IF NOT EXISTS edits_target ON edits(target_type,target_id,seq DESC);
CREATE UNIQUE INDEX IF NOT EXISTS edits_pending ON edits(target_type,target_id) WHERE state='pending';
CREATE INDEX IF NOT EXISTS edits_claim ON edits(seq) WHERE state='pending';

CREATE TABLE IF NOT EXISTS upload_output_limits (
    photo_id TEXT PRIMARY KEY REFERENCES uploads(id),
    max_32px_blocks INTEGER NOT NULL CHECK(max_32px_blocks > 0)
);

CREATE TABLE IF NOT EXISTS moderation_jobs (
    kind TEXT NOT NULL CHECK(kind IN ('image','edit')),
    target_id TEXT NOT NULL,
    remote_id TEXT,
    blocked INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(kind, target_id)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS render_options (
    photo_id TEXT PRIMARY KEY REFERENCES uploads(id),
    first_quality INTEGER NOT NULL CHECK(first_quality BETWEEN 1 AND 100)
);
CREATE TABLE IF NOT EXISTS thumbnails (
    photo_id TEXT PRIMARY KEY REFERENCES uploads(id),
    request_key TEXT NOT NULL UNIQUE,
    job_id TEXT,
    object_id TEXT UNIQUE,
    bytes INTEGER,
    state TEXT NOT NULL DEFAULT 'queued' CHECK(state IN ('queued','submitting','converting','ready','discard','failed')),
    lease TEXT,
    next_at INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS account_tours (
    owner TEXT NOT NULL REFERENCES accounts(id),
    tour TEXT NOT NULL CHECK(tour IN ('home','dashboard','photos','albums')),
    status TEXT NOT NULL CHECK(status IN ('pending','completed','skipped')),
    PRIMARY KEY(owner,tour)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS thumbnail_hashes (
    photo_id TEXT PRIMARY KEY REFERENCES thumbnails(photo_id) ON DELETE CASCADE,
    hash BLOB NOT NULL
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS thumbnails_due ON thumbnails(state,next_at);
CREATE TABLE IF NOT EXISTS album_paths (
    owner TEXT NOT NULL REFERENCES accounts(id),
    slug TEXT NOT NULL,
    album_id TEXT NOT NULL REFERENCES albums(id) ON DELETE CASCADE,
    PRIMARY KEY(owner,slug)
);

-- Keep source payloads out of frequently updated queue and review rows.
CREATE TABLE IF NOT EXISTS upload_sources (
    photo_id TEXT PRIMARY KEY REFERENCES uploads(id),
    bytes BLOB NOT NULL
);
CREATE TRIGGER IF NOT EXISTS uploads_release_source AFTER UPDATE OF state ON uploads
WHEN OLD.state='queued' AND NEW.state!='queued'
BEGIN DELETE FROM upload_sources WHERE photo_id=NEW.id; END;

CREATE TABLE IF NOT EXISTS library_versions (
    owner TEXT PRIMARY KEY REFERENCES accounts(id),
    revision INTEGER NOT NULL
);
CREATE TRIGGER IF NOT EXISTS library_upload_added AFTER INSERT ON uploads
 BEGIN
    INSERT INTO library_versions(owner,revision) VALUES (NEW.owner,1)
        ON CONFLICT(owner) DO UPDATE SET revision=revision+1;
END;
CREATE TRIGGER IF NOT EXISTS library_upload_changed AFTER UPDATE OF state,review_reason ON uploads
WHEN NEW.state IS NOT OLD.state OR NEW.review_reason IS NOT OLD.review_reason BEGIN
    INSERT INTO library_versions(owner,revision) VALUES (NEW.owner,1)
        ON CONFLICT(owner) DO UPDATE SET revision=revision+1;
END;
CREATE TRIGGER IF NOT EXISTS library_text_added AFTER INSERT ON edits
WHEN NEW.target_type='photo' BEGIN
    INSERT INTO library_versions(owner,revision) VALUES ((SELECT owner FROM uploads WHERE id=NEW.target_id),1)
        ON CONFLICT(owner) DO UPDATE SET revision=revision+1;
END;
CREATE TRIGGER IF NOT EXISTS library_text_changed AFTER UPDATE OF state,reason ON edits
WHEN NEW.target_type='photo' AND (NEW.state IS NOT OLD.state OR NEW.reason IS NOT OLD.reason) BEGIN
    INSERT INTO library_versions(owner,revision) VALUES ((SELECT owner FROM uploads WHERE id=NEW.target_id),1)
        ON CONFLICT(owner) DO UPDATE SET revision=revision+1;
END;
CREATE TRIGGER IF NOT EXISTS library_thumb_changed AFTER UPDATE OF state ON thumbnails
WHEN NEW.state='ready' AND OLD.state!='ready' BEGIN
    INSERT INTO library_versions(owner,revision) VALUES ((SELECT owner FROM uploads WHERE id=NEW.photo_id),1)
        ON CONFLICT(owner) DO UPDATE SET revision=revision+1;
END;
CREATE TRIGGER IF NOT EXISTS library_album_draft AFTER INSERT ON edits
WHEN NEW.target_type='album' BEGIN
    INSERT INTO library_versions(owner,revision) SELECT owner,1 FROM albums WHERE id=NEW.target_id
        ON CONFLICT(owner) DO UPDATE SET revision=revision+1;
END;
CREATE TRIGGER IF NOT EXISTS library_album_review AFTER UPDATE OF state ON edits
WHEN NEW.target_type='album' AND NEW.state IS NOT OLD.state BEGIN
    INSERT INTO library_versions(owner,revision) SELECT owner,1 FROM albums WHERE id=NEW.target_id
        ON CONFLICT(owner) DO UPDATE SET revision=revision+1;
END;
CREATE TRIGGER IF NOT EXISTS library_album_deleted AFTER DELETE ON albums BEGIN
    INSERT INTO library_versions(owner,revision) VALUES(OLD.owner,1)
        ON CONFLICT(owner) DO UPDATE SET revision=revision+1;
END;
