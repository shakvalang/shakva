# ADR-0003: Share source files across concurrent readers

Date: 2026-12-02

Status: accepted

## Context

Reading a file can take long enough to block unrelated lookups if the loader holds an exclusive lock during I/O. Two callers loading the same path must still get the same file ID and source range.

## Decision

Protect the [source map](../../bootstrap/src/source_file/source_map.rs) with an `RwLock` and return `Arc<SourceFile>` handles. On a cache miss, read the file outside the lock. Check the path again under the write lock before assigning an ID and range.

## Consequences

Readers can keep using a file after releasing the lock. Concurrent loads may read the same path twice, but only the first registration supplies the text for that path for the lifetime of the map.
