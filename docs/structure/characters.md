# Character Structure

This document describes the intended structure for local and remote characters.

## Local Player Scene

Intended shape:

```text
LocalPlayer(CharacterBody3D)
  CollisionShape3D
  VisualRoot(Node3D)
    ImportedModel
      AnimationPlayer
      AnimationTree(optional)
      ModelController
  DebugColliderMesh(optional)
  AnimationController
  Components
    Input
    TransformSync or PresenceSync
    Cosmetics
    Interaction
    Stats
    Inventory
  StateMachine
    Idle
    Walk
    Jump
    Fall
    Emote
    Attack
```

Current implementation may not yet include every listed component or state. New work should move toward this shape unless a decision record supersedes it.

## Actor API

The player root should expose a narrow API for shared body mechanics and state-facing requests.

Examples:

```gdscript
func has_move_input() -> bool
func get_move_direction() -> Vector3
func set_locomotion_state(state_key: StringName) -> void
func stop_ground(deceleration: float, gravity: float, delta: float) -> void
func move_ground(direction: Vector3, speed: float, acceleration: float, gravity: float, delta: float) -> void
```

Add actor API methods when multiple states need the same low-level body mechanic. Do not add actor API methods for feature-specific logic that belongs in a component.

## State Scripts

State scripts should own behavior parameters and decisions.

Examples:

- `Walk` owns walk speed, acceleration, and transition rules.
- `Idle` owns idle deceleration and transition rules.
- `Jump` should own jump impulse and air transition rules.
- `Emote` should own emote behavior rules but call an emote/animation component for playback and sync.

States should call actor/component APIs rather than direct reducers or arbitrary node paths.

## Components

Components should be feature-domain owners.

Recommended components:

- `PlayerInputComponent` - Captures local input. Can later be swapped with AI or replay input.
- `PlayerAnimationController` - Owns actor-level animation policy and delegates model-specific playback to the model's `CharacterModelController`.
- `TransformSyncComponent` or `PresenceSyncComponent` - Syncs world-space transform/presence.
- `CosmeticsComponent` - Applies equipped cosmetics and owns cosmetic sync.
- `InteractionComponent` - Tracks interactable targets and interaction requests.
- `StatsComponent` - Owns health, energy, buffs, or other character stats.
- `InventoryComponent` - Owns inventory actions and inventory sync.

Avoid components whose only purpose is wrapping one state behavior. Prefer a state or actor API for that.

## Model Animation Interface

Character models should expose a model-owned animation interface instead of making player scripts know imported clip names or rig internals.

Recommended model shape:

```text
ImportedModel(Node3D)
  Armature/Skeleton/meshes
  AnimationPlayer
  AnimationTree(optional, model-owned)
  ModelController(CharacterModelController implementation)
```

The player-level `PlayerAnimationController` should hold a direct exported `CharacterModelController` reference and delegate semantic requests to it:

```gdscript
model_controller.play_locomotion(&"idle")
model_controller.play_locomotion(&"walk")
model_controller.play_action(&"wave")
```

Each model maps those semantic keys to its own implementation details. For example, the chibi model maps `idle` and `walk` into a model-owned `AnimationTree` blend space over the imported `Idle` and `Walk` clips.

Do not make actor, state, or remote replication code depend on Blender import clip names such as `Idle` or `Walk`. Those names are model implementation details.

Do not make `PlayerAnimationController` search inside the model tree or manipulate `AnimationPlayer`, `AnimationTree`, model collision shapes, skeletons, meshes, or imported clip names. Those are model/controller responsibilities.

## Model Attachment Interface

Character models should also expose semantic attachment slots through their `CharacterModelController`.

Recommended model shape for attachments:

```text
ImportedModel(Node3D)
  Armature/Skeleton3D
    HeadAttachment(BoneAttachment3D -> head)
      HeadSocket(Node3D)
    HandLeftAttachment(BoneAttachment3D -> hand.L)
      HandLeftSocket(Node3D)
    HandRightAttachment(BoneAttachment3D -> hand.R)
      HandRightSocket(Node3D)
  ModelController(CharacterModelController implementation)
```

The bone attachment follows a rig bone. The socket child is the editable fitting point. Move/rotate/scale sockets in the model scene to fit accessories instead of making player or cosmetic code know bone names.

Use stable semantic slot keys at the game layer:

- `head` - hats, hair, head accessories.
- `face` - glasses, masks, face accessories.
- `back` - backpacks, capes, wings.
- `hand_l` and `hand_r` - gloves, held items, bracelets.
- `foot_l` and `foot_r` - shoes, skates, foot accessories.

Paired cosmetics should be represented as one cosmetic definition with multiple attachment pieces. For example, shoes are one inventory/loadout item containing one piece for `foot_l` and one piece for `foot_r`; gloves are one item containing `hand_l` and `hand_r`. This keeps inventory and loadouts player-facing while still allowing each visible mesh piece to attach to a different bone.

Player, remote replication, and inventory code should not reference skeleton bone names such as `head`, `hand.L`, or `foot.R`. Those are model implementation details hidden behind the model controller's attachment slot API.

## Remote Characters

Remote characters should not run local input or local behavior states by default.

Recommended shape:

```text
RemotePlayer(CharacterBody3D or Node3D)
  VisualRoot
    ImportedModel
      AnimationPlayer
      AnimationTree(optional)
      ModelController
  AnimationController
  Components
    SnapshotInterpolation
    Cosmetics
    RemoteVisualState
```

Remote transform and locomotion visuals are usually derived from database snapshots. Semantic actions such as emotes or attacks can be replicated by their owning feature components.

## Remote Character Data Flow

Remote player nodes should be consumers of subscribed replicated data. They should not own local gameplay authority.

Recommended flow:

```text
SpacetimeDB row/subscription update
  -> PresenceManager decides whether the remote actor should exist
  -> RemotePlayer.apply_presence_snapshot(...) or feature-specific component update
  -> SnapshotInterpolation updates transform targets
  -> AnimationController updates derived or semantic visual state
  -> CosmeticsComponent updates equipped model parts/materials
```

The presence manager should stay responsible for remote actor lifetime and scope:

- Spawn remote actor when subscribed data says the player belongs in the visible instance/space.
- Despawn remote actor when the player leaves scope.
- Forward row data to the remote actor or the owning remote component.

Remote feature components should own their own replicated domain:

- `SnapshotInterpolationComponent` consumes presence/transform snapshots and smooths position/rotation.
- `RemoteVisualStateComponent` consumes semantic visual state such as emotes, sitting, fishing, attack/cast state, or activity-specific animation state.
- `CosmeticsComponent` consumes cosmetic loadout rows and applies model attachments/materials.

Do not put every remote feature into `RemotePlayer.apply_presence_snapshot(...)`. That method can exist as a thin router for early implementation, but durable feature logic should move into the component that owns that domain.

## Subscription Ownership

Subscriptions should be scoped by gameplay context and feature need.

Examples:

- Test place / world instance scene subscribes to presence rows for the active instance.
- Cosmetics subscription should include visible players only, or cache player cosmetic summaries if that is cheaper.
- Emote/action state subscription should be active only for visible nearby players or the current instance.

The Godot scene that creates the visible world scope should clean up subscriptions when it exits the tree. Remote components should assume data may arrive, update, or disappear at any time.
