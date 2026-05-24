# 0001: Character Component Architecture

Status: Accepted

Date: 2026-05-10

## Context

Constantia characters need to support local players, remote players, cosmetics, animations, progression, multiplayer presence, activities, social spaces, and future combat/minigame behaviors.

Godot encourages composition through scene trees, but over-componentizing behavior can produce wrapper scripts with unclear ownership. The goal is to keep systems decoupled while preserving clear authority over behavior, state, and replication.

## Decision

Characters use an actor root, feature components, and a state machine:

- The character root, currently `LocalPlayer`, is the actor/orchestrator and owns shared `CharacterBody3D` mechanics through a narrow public API.
- Components represent reusable feature domains, such as input, animation, cosmetics, stats, interaction, inventory, and transform/presence sync.
- States represent behavior modes, such as idle, walk, jump, attack, emote, stunned, fishing, sitting, or minigame-specific control.
- States decide behavior and pass intent/parameters to the actor or feature components.
- Feature components own feature-specific runtime state and feature-specific replication.
- Cross-system notifications use local signals or `EventBus` when the sender should not know who listens.

## Boundaries

### Character Root

The actor root should:

- Own `CharacterBody3D` calls such as `move_and_slide`.
- Expose a small motor-style API for states, for example `move_ground(...)`, `stop_ground(...)`, `jump(...)`, or `apply_knockback(...)`.
- Own high-level references to required local components.
- Start and update the state machine.
- Emit actor-level events when shared state changes, such as transform changes.

The actor root should not:

- Contain cosmetics, inventory, stats, or activity-specific business logic.
- Call database reducers for every feature directly.
- Become a god object for all gameplay rules.

### States

States should:

- Own behavior decisions and behavior tuning for that state.
- Call the actor public API and component public APIs.
- Transition to other states based on input, actor status, or component state.
- Request semantic animation states, such as idle, walk, cast, emote, or stunned.

States should not:

- Directly call database reducers in normal gameplay.
- Reach into arbitrary sibling nodes through hardcoded paths.
- Own durable feature data such as equipped cosmetics, inventory contents, or account progression.
- Duplicate low-level `CharacterBody3D` plumbing when the actor root already exposes it.

### Components

Components should:

- Own one feature domain.
- Keep their public API small and explicit.
- Use exported references for required local dependencies.
- Emit signals for state changes other systems may care about.
- Own replication for their own domain when that domain has replicated data.

Components should not:

- Become generic dumping grounds.
- Know unrelated feature domains.
- Depend on the whole scene tree layout beyond explicit exported dependencies.

## Replication

Replication is feature-scoped, not centralized in one giant script.

Examples:

- `TransformSyncComponent` or `PresenceSyncComponent` owns position, rotation, instance, and world-space presence sync.
- `CosmeticsComponent` owns equipped cosmetic state, applies visuals, and syncs cosmetic selections.
- `InventoryComponent` owns inventory interactions and inventory-related reducer calls.
- `StatsComponent` owns stats and syncs stat mutations when required.

States should generally not call reducers directly. They should update actor/component state, and the relevant component decides whether and how to sync it.

Exception: a state may call a high-level component API that triggers replication internally, such as `emote_component.play_emote(&"wave")`.

## Animation

Animation playback is a feature component responsibility.

Locomotion animation for remote players may be derived from transform velocity. Replicate animation state only when it is semantically meaningful, such as emotes, attacks, casting, stunned, sitting, fishing, or activity-specific actions.

## Cosmetics And Attachments

Cosmetics use feature-scoped ownership:

- `CosmeticsComponent` owns applying equipped cosmetic definitions and later owns cosmetic loadout sync.
- `CharacterModelController` owns model-specific attachment slots and hides skeleton/bone details.
- Cosmetic definitions can contain multiple attachment pieces so paired items, such as shoes or gloves, remain one player-facing item while attaching to separate left/right model slots.

Actor, state, inventory, and replication code should use semantic slot keys such as `head`, `hand_l`, `hand_r`, `foot_l`, and `foot_r`. Only the concrete model controller should map those semantic slots to rig-specific bone attachments or socket nodes.

## Tradeoffs

This structure avoids two failure modes:

- A giant replication component that knows every gameplay feature.
- Scattered reducer calls across state scripts and UI scripts.

It does require discipline: each new feature needs a clear owner component or state, and unclear ownership should be resolved by updating docs before implementation.

## Consequences

Future character work should first decide:

- Is this a behavior mode? Add or update a state.
- Is this a reusable capability/domain? Add or update a component.
- Is this shared body mechanics? Add a narrow actor API.
- Is this replicated data? Put sync logic in the owning feature component.
