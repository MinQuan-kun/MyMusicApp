# Miku Music backup v1

Both native apps read and write the same ZIP format. `shared/fixtures/backup-v1.json` is the example manifest. No database file or platform-specific absolute path is transferred.

The archive contains `manifest.json` (UTF-8 JSON) and optional `media/<track-id>.<extension>` entries. The manifest has `version: 1`, `tracks`, and `playlists`.

Each track has `id`, `title`, `artist`, `durationMs`, `sourceType` (`local` or `youtube`), `sourceUri`, and nullable `mediaPath`. YouTube source URIs are canonical `https://www.youtube.com/watch?v=<11-character-id>` links, never expiring audio URLs. Local exports use `local:<id>` instead of the original platform path. IDs are stable UUIDs; readers accept 1–128 ASCII letters, digits, `_`, and `-`.

Each playlist has `id`, nonempty `name`, and ordered `trackIds`. Duplicate track membership is removed. Import merges tracks by original source and then stable ID; a playlist with the same ID is updated. Missing media on metadata-only backups remains unavailable locally until the user chooses a replacement file or downloads the YouTube item. Existing offline files are retained when the imported track has no media.

Readers reject unsupported versions, duplicate ZIP names, path traversal, drive prefixes, unsafe filenames, duplicate IDs, unknown source types and dangling playlist references. Limits: 8 MiB manifest, 100,000 tracks, 10,000 playlists, 100,001 ZIP entries, 4 GiB per media file. Media is copied in bounded chunks to temporary files, then installed under generated filenames. Database changes commit atomically; failed imports remove newly created files. Export does not serialize playback state or transient download state.

Supported extensions: `mp3`, `m4a`, `aac`, `flac`, `wav`, `ogg`. Android SAF copies archive data into the app cache before validating; temporary copies are removed afterward. Ensure sufficient disk space for the archive and extracted media.
