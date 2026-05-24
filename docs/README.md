# Constantia Docs

This directory records architecture decisions, code structure expectations, and implementation notes that should guide future work.

Before changing core architecture, scene structure, networking, replication, auth, or database schema, read the relevant docs here first. If a change intentionally departs from an existing decision, update or supersede that decision in the same change.

## Layout

- `decisions/` - Architecture Decision Records. These are durable choices and tradeoffs.
- `structure/` - Current intended structure for major systems.

## Current Required Reads

- `decisions/0001-character-component-architecture.md` - Character, component, state, and replication boundaries.
- `structure/characters.md` - Intended player/character scene and script structure.
